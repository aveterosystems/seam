// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import com.avetero.seam.protocol.v1.SendStatus
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowContentResolver

/** The MMS store as Android has it: one picture MMS (id 1, image part 11) that failed to send. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
class SmsStoreTest {
    private val context: Application = RuntimeEnvironment.getApplication()

    /** Wider than a whole picture goes (2048 px): sent as a JPEG, not the PNG it is. */
    private val png = Bitmap.createBitmap(2100, 40, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLUE) }
        .let { b -> ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray() }

    class Mms : ContentProvider() {
        override fun onCreate() = true
        override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?, sort: String?): Cursor {
            val c = MatrixCursor(projection)
            when (uri.path.orEmpty()) {
                "", "/" -> c.addRow(arrayOf<Any?>(1L, 1_000L, 5L, 1L)) // _id, date (s), msg_box 5: failed
                "/part" -> when (selection) {
                    "mid = ?" -> if (args!![0] == "1") {
                        c.addRow(arrayOf<Any?>("text/plain", "Look", 10L))
                        c.addRow(arrayOf<Any?>("image/png", null, 11L))
                    }
                    "_id = ? AND mid = ?" -> if (args!![0] == "11" && args[1] == "1") c.addRow(arrayOf<Any?>("image/png"))
                }
            }
            return c
        }
        override fun getType(uri: Uri): String? = null
        override fun insert(uri: Uri, values: ContentValues?): Uri? = null
        override fun delete(uri: Uri, s: String?, a: Array<out String>?) = 0
        override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
    }

    private fun store(): SmsStore {
        ShadowContentResolver.registerProviderInternal("mms", Mms().apply { onCreate() })
        shadowOf(context.contentResolver).registerInputStreamSupplier(Uri.parse("content://mms/part/11")) { ByteArrayInputStream(png) }
        return SmsStore(context.contentResolver)
    }

    @Test
    fun an_mms_in_the_failed_box_is_failed_and_its_send_is_matched_to_it() {
        val t = store().thread(7, perPage = 10)!!
        val m = t.messages.single()
        assertEquals(SendStatus.SEND_STATUS_FAILED, m.status)
        val failed = SentText("c1", 7, "+15550100", "Look", 1_000_000, SendStatus.SEND_STATUS_FAILED, mms = true)
        val shown = Threads.sms(t, { null }, 0, canSend = true, sent = listOf(failed)).messagesList
        assertEquals("one message, not the store's and the send's", listOf("c1"), shown.map { it.clientId })
    }

    @Test
    fun a_pictures_type_is_what_it_goes_as() {
        val p = store().thread(7, perPage = 10)!!.messages.single().pictures.single()
        assertEquals("mp11", p.id)
        assertEquals("image/jpeg", p.mime)
        assertEquals(2100, p.width)
    }

    @Test
    fun a_part_is_given_only_for_its_own_message() {
        val s = store()
        assertNotNull(s.part(mid = 1, part = 11))
        assertNull(s.part(mid = 2, part = 11))
    }
}
