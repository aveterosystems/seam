// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.app.Notification
import android.app.Person
import android.os.Process
import android.service.notification.StatusBarNotification
import com.avetero.seam.feature.notifications.AppEntry
import com.avetero.seam.feature.notifications.AppMode
import com.avetero.seam.feature.notifications.NotificationPrefs
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.protocol.v1.ReplyKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Messages decides which chats it takes by its own switches, not Computer notifications'. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class ChatAppsTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val jo = Person.Builder().setName("Jo Lee").setUri("tel:+44 7700 900123").build()

    private fun notification(app: String, secret: Boolean = false): StatusBarNotification {
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
            .addMessage(Notification.MessagingStyle.Message("Lunch Sunday?", 1_000, jo))
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style)
            .setVisibility(if (secret) Notification.VISIBILITY_SECRET else Notification.VISIBILITY_PRIVATE).build()
        @Suppress("DEPRECATION")
        return StatusBarNotification(app, app, 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    private fun takes(sbn: StatusBarNotification, asked: Boolean = true, paused: Boolean = false, apps: ChatApps = ChatApps()) =
        NotificationsFeature.isConversation(sbn.notification) && ChatApps.takes(
            sbn.packageName, own = "com.avetero.seam", secret = sbn.notification.visibility == Notification.VISIBILITY_SECRET,
            asked = asked, paused = paused, apps = apps,
        )

    @Test fun aChatFromAnAppOffForComputerNotificationsIsStillTaken() {
        // Computer notifications: off altogether, this app Off, Quiet while unlocked on. None of it is an input
        val banners = NotificationPrefs(enabled = false, quietWhileUsingPhone = true, apps = listOf(AppEntry("com.google.android.apps.messaging", "Messages", AppMode.Off)))
        assertEquals(AppMode.Off, banners.mode("com.google.android.apps.messaging"))
        assertTrue("every app starts on in Messages, RCS included", takes(notification("com.google.android.apps.messaging")))
        assertTrue(takes(notification("com.whatsapp")))
    }

    @Test fun anAppSwitchedOffInMessagesIsNotTaken() {
        val apps = ChatApps().switched("com.whatsapp", on = false)
        assertFalse(takes(notification("com.whatsapp"), apps = apps))
        assertTrue("others stay on", takes(notification("org.thoughtcrime.securesms"), apps = apps))
        assertTrue("on again", takes(notification("com.whatsapp"), apps = apps.switched("com.whatsapp", on = true)))
    }

    @Test fun pausedSecretSeamsOwnAndNotSetUpAreNeverTaken() {
        assertFalse("paused", takes(notification("com.whatsapp"), paused = true))
        assertFalse("marked secret for the lock screen", takes(notification("com.whatsapp", secret = true)))
        assertFalse("Seam's own", takes(notification("com.avetero.seam")))
        assertFalse("the computer hasn't asked for conversations", takes(notification("com.whatsapp"), asked = false))
    }

    @Test fun onlyConversationsAreHandedToMessages() {
        val plain = Notification.Builder(context, "x").setSmallIcon(android.R.drawable.ic_dialog_info).setContentText("Your order shipped").build()
        assertFalse(NotificationsFeature.isConversation(plain))
        assertTrue(NotificationsFeature.isConversation(notification("com.whatsapp").notification))
    }

    @Test fun switchingAnAppOffDropsItsChatsAndPictures() {
        val log = ChatLog()
        val wa = log.add(ChatEvent("com.whatsapp", "WhatsApp", "jo", "Jo", false, "k1", true, listOf(ChatMessage("Jo", "Hi", 1_000)))).single()
        val signal = log.add(ChatEvent("org.signal", "Signal", "sam", "Sam", false, "k2", true, listOf(ChatMessage("Sam", "Yo", 1_000)))).single()
        val cache = PictureCache()
        cache.put("p1", ByteArray(10), "image/jpeg", "com.whatsapp")
        cache.put("p2", ByteArray(20), "image/jpeg", "org.signal")
        assertEquals("its conversations, for removed_threads", listOf(wa), log.drop("com.whatsapp"))
        cache.drop("com.whatsapp")
        assertFalse(log.has(wa))
        assertTrue(log.has(signal))
        assertNull(cache.get("p1"))
        assertEquals(20, cache.bytes)
    }

    @Test fun switchesSurviveSavingAndStartOn() {
        val a = ChatApps().seen("com.whatsapp", "WhatsApp").seen("org.signal", "Signal").switched("org.signal", on = false)
        assertEquals(a, ChatApps.fromJson(a.toJson()))
        assertEquals(listOf("Signal", "WhatsApp"), a.seen.map { it.name })
        assertTrue(ChatApps().on("anything"))
        assertEquals(ChatApps(), ChatApps.fromJson("{"))
    }

    @Test fun theDefaultSmsAppsChatNamesTheNumberForATextReply() {
        val e = ChatReader.read(notification("com.google.android.apps.messaging"), "Messages", canReply = false)!!
        assertEquals("+447700900123", e.number)
        val log = ChatLog()
        val id = log.add(e).single()
        assertEquals("no notification, can't text", ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0)!!.reply)
        assertEquals("no notification, can text", ReplyKind.REPLY_KIND_SMS, log.thread(id, 0, canText = true)!!.reply)
        assertEquals("com.google.android.apps.messaging", Threads.chatApp(id))
    }

    @Test fun aNumberIsReadOnlyWhenItIsOneAndUnambiguous() {
        assertEquals("+15551234567", ChatReader.numberOf(listOf("tel:+1 (555) 123-4567"), listOf(null)))
        assertEquals("a key that's a number", "07700900123", ChatReader.numberOf(listOf(null), listOf("07700 900123")))
        assertEquals("a tel: link wins over a key", "123456", ChatReader.numberOf(listOf("tel:123456"), listOf("999999")))
        assertEquals("a contact lookup key isn't a number", "", ChatReader.numberOf(listOf(null), listOf("0r1-2C3E4A")))
        assertEquals("two numbers: never guess", "", ChatReader.numberOf(listOf("tel:111111", "tel:222222"), emptyList()))
        assertEquals("", ChatReader.numberOf(listOf("mailto:jo@example.com"), listOf(null)))
    }
}
