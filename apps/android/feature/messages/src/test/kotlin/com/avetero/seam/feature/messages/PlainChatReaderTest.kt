// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.app.Notification
import android.os.Process
import android.service.notification.StatusBarNotification
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** An app the user added by hand: its plain notifications are read as chats. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class PlainChatReaderTest {
    private val context: Application = RuntimeEnvironment.getApplication()

    private fun plain(
        app: String = "com.chat", id: Int = 7, title: String? = "Jo Lee", text: String? = "Lunch Sunday?", big: String? = null,
        secret: Boolean = false, flags: Int = 0, category: String? = null, progress: Int = 0, indeterminate: Boolean = false,
    ): StatusBarNotification {
        val b = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setWhen(5_000)
            .setVisibility(if (secret) Notification.VISIBILITY_SECRET else Notification.VISIBILITY_PRIVATE)
        title?.let(b::setContentTitle)
        text?.let(b::setContentText)
        big?.let { b.setStyle(Notification.BigTextStyle().bigText(it)) }
        category?.let(b::setCategory)
        if (progress > 0 || indeterminate) b.setProgress(progress, 0, indeterminate)
        val n = b.build().apply { this.flags = this.flags or flags }
        @Suppress("DEPRECATION")
        return StatusBarNotification(app, app, id, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    @Test fun theTitleIsWhoWroteAndTheTextIsTheMessage() {
        val e = PlainChatReader.read(plain(), "Chat", canReply = true)!!
        assertEquals("Jo Lee", e.title)
        assertEquals(listOf(ChatMessage("Jo Lee", "Lunch Sunday?", 5_000)), e.messages)
        assertFalse(e.group)
        assertTrue("its reply action answers it", e.canReply)
        assertEquals("never texted", "", e.number)
    }

    @Test fun theWholeTextIsReadWhenThereIsMore() {
        assertEquals("Lunch Sunday? At one, by the river", PlainChatReader.read(plain(big = "Lunch Sunday? At one, by the river"), "Chat", false)!!.messages.single().text)
    }

    @Test fun oneConversationPerAppAndTitle() {
        val a = PlainChatReader.read(plain(id = 1), "Chat", false)!!
        assertEquals("another notification from Jo", a.threadId, PlainChatReader.read(plain(id = 2, text = "Or Monday"), "Chat", false)!!.threadId)
        assertNotEquals(a.threadId, PlainChatReader.read(plain(title = "Sam"), "Chat", false)!!.threadId)
        assertNotEquals("another app's Jo", a.threadId, PlainChatReader.read(plain(app = "com.other"), "Chat", false)!!.threadId)
        assertEquals("no title: the app's name", "Chat", PlainChatReader.read(plain(title = null), "Chat", false)!!.title)
    }

    @Test fun nothingToReadIsNoChat() {
        assertNull("no text", PlainChatReader.read(plain(text = null), "Chat", false))
        assertNull("a group's summary", PlainChatReader.read(plain(flags = Notification.FLAG_GROUP_SUMMARY), "Chat", false))
        assertNull("ongoing, as a call or an upload", PlainChatReader.read(plain(flags = Notification.FLAG_ONGOING_EVENT), "Chat", false))
    }

    @Test fun secretOrPausedItsNeverTaken() {
        val apps = ChatApps().add(ChatApp("com.chat", "Chat"))
        fun takes(sbn: StatusBarNotification, paused: Boolean = false) = ChatApps.takes(sbn, "com.avetero.seam", asked = true, paused = paused, apps = apps)
        assertTrue(takes(plain()))
        assertFalse("marked secret for the lock screen", takes(plain(secret = true)))
        assertFalse("paused", takes(plain(), paused = true))
        assertFalse("removed again", ChatApps.takes(plain(), "com.avetero.seam", asked = true, paused = false, apps = apps.remove("com.chat")))
    }

    @Test fun whatNobodyWroteIsNoChat() {
        assertNull("a download's progress", PlainChatReader.read(plain(progress = 100), "Chat", false))
        assertNull("a backup still starting", PlainChatReader.read(plain(indeterminate = true), "Chat", false))
        for (c in listOf(Notification.CATEGORY_CALL, Notification.CATEGORY_ALARM, Notification.CATEGORY_NAVIGATION, Notification.CATEGORY_TRANSPORT, Notification.CATEGORY_SYSTEM)) {
            assertNull(c, PlainChatReader.read(plain(category = c), "Chat", false))
        }
        assertEquals("a message is still one", "Lunch Sunday?", PlainChatReader.read(plain(category = Notification.CATEGORY_MESSAGE), "Chat", false)!!.messages.single().text)
        assertEquals("so is an email", "Lunch Sunday?", PlainChatReader.read(plain(category = Notification.CATEGORY_EMAIL), "Chat", false)!!.messages.single().text)
    }
}
