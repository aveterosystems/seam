// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.app.Notification
import android.app.Person
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import android.os.Process
import android.service.notification.StatusBarNotification
import org.robolectric.RuntimeEnvironment
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** WhatsApp-shaped notifications: a photo by data URI, by big picture, or neither. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
class ChatPicturesTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val jo = Person.Builder().setName("Jo Lee").build()
    private val photo = Uri.parse("content://com.example.chat.media/42")

    /** A busy picture, so JPEG has work to do: stripes and a gradient. */
    private fun bitmap(w: Int, h: Int): Bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply {
        for (y in 0 until h step 3) for (x in 0 until w step 3) setPixel(x, y, Color.rgb((x * 7) % 256, (y * 13) % 256, ((x + y) * 5) % 256))
    }

    private fun jpeg(b: Bitmap) = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, 95, it) }.toByteArray()

    private fun notification(uri: Uri? = null, big: Bitmap? = null): StatusBarNotification {
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
            .addMessage(Notification.MessagingStyle.Message("Are we still on for lunch?", 1_000, jo))
            .addMessage(Notification.MessagingStyle.Message("📷 Photo", 2_000, jo).apply { if (uri != null) setData("image/jpeg", uri) })
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style).build()
        if (big != null) n.extras.putParcelable(Notification.EXTRA_PICTURE, big)
        @Suppress("DEPRECATION")
        return StatusBarNotification("com.whatsapp", "com.whatsapp", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 2_000)
    }

    private fun read(sbn: StatusBarNotification): ChatEvent = ChatPictures.load(context, ChatReader.read(sbn, "WhatsApp", canReply = true)!!)

    private fun assertTravels(p: Picture) {
        assertTrue(p.preview.size in 1..16_000)
        val preview = BitmapFactory.decodeByteArray(p.preview, 0, p.preview.size)
        assertTrue(maxOf(preview.width, preview.height) <= 320)
        assertTrue(p.full.size <= 1_500_000)
        assertTrue(maxOf(p.width, p.height) <= 2048)
        assertEquals("image/jpeg", p.mime)
    }

    @Test
    fun a_photo_by_data_uri_is_read_once_scaled_and_shown() {
        shadowOf(context.contentResolver).registerInputStream(photo, ByteArrayInputStream(jpeg(bitmap(3000, 2000))))
        val e = read(notification(uri = photo))
        val p = e.messages.last().picture!!
        assertTravels(p)
        assertEquals(2048 to 1365, p.width to p.height)
        assertNull(e.messages.first().picture) // words only
        assertNull(e.bigPicture) // nothing kept of the original
        val log = ChatLog()
        val m = log.thread(log.add(e).single(), 0)!!.messagesList.last()
        assertEquals("", m.attachment) // shown, so no label
        assertEquals("", m.text) // nor the app's "📷 Photo" as a caption
        assertEquals(p.id, m.picturesList.single().id)
        assertTrue(m.picturesList.single().preview.size() in 1..16_000)
    }

    @Test
    fun whatsapps_big_picture_goes_to_the_newest_incoming_message() {
        val e = read(notification(big = bitmap(1600, 1200)))
        val p = e.messages.last().picture!!
        assertTravels(p)
        assertEquals(1600 to 1200, p.width to p.height)
        assertTrue(p.id.startsWith(e.messages.last().id + ":"))
        assertNull(e.messages.first().picture)
    }

    @Test
    fun an_unreadable_uri_falls_through_to_the_big_picture() {
        // No stream registered: opening it fails, as a URI without a grant does
        val e = read(notification(uri = photo, big = bitmap(800, 600)))
        assertNotNull(e.messages.last().picture)
    }

    @Test
    fun neither_leaves_the_photo_label() {
        val e = read(notification(uri = photo))
        assertNull(e.messages.last().picture)
        val log = ChatLog()
        val m = log.thread(log.add(e).single(), 0)!!.messagesList.last()
        assertEquals("Photo", m.attachment)
        assertEquals(0, m.picturesCount)
    }

    @Test
    fun posted_again_the_same_picture_isnt_added_twice_and_one_downloaded_since_joins_its_message() {
        val log = ChatLog()
        val id = log.add(read(notification())).single() // the photo not downloaded yet: a label
        val big = bitmap(900, 700)
        assertEquals(listOf(id), log.add(read(notification(big = big))))
        val m = log.thread(id, 0)!!.messagesList.last()
        assertEquals(1, m.picturesCount)
        assertEquals("", m.attachment)
        assertEquals("", m.text)
        assertEquals(emptyList<String>(), log.add(read(notification(big = big)))) // re-posted: nothing changed
        assertEquals(1, log.thread(id, 0)!!.messagesList.last().picturesCount)
        // Another picture is another id
        assertNotEquals(m.picturesList.single().id, read(notification(big = bitmap(901, 700))).messages.last().picture!!.id)
    }

    @Test
    fun only_the_apps_own_word_for_a_picture_is_dropped_never_a_real_caption() {
        for (label in listOf("📷 Photo", "Photo", " photo ", "📷", "")) assertEquals("", ChatLog.caption(label))
        for (text in listOf("Photo of the view", "📷 Look at this", "Photos")) assertEquals(text, ChatLog.caption(text))
    }

    @Test
    fun pausing_drops_the_pictures_back_to_their_label() {
        val log = ChatLog()
        val id = log.add(read(notification(big = bitmap(400, 300)))).single()
        log.dropPictures()
        val m = log.thread(id, 0)!!.messagesList.last()
        assertEquals(0, m.picturesCount)
        assertEquals("Photo", m.attachment)
    }

    @Test
    fun a_huge_picture_is_decoded_down_never_whole() {
        // 8000 × 6000 whole would be 192 MB of pixels; decoded to the size it goes at, it's 16 MB
        val p = Pictures.fromBytes("n:1:a", jpeg(bitmap(8000, 6000)), "image/jpeg")!!
        assertTravels(p)
        assertFalse(p.full.isEmpty())
    }
}
