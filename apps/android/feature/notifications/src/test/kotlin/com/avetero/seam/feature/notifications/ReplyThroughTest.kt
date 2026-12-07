// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

import android.app.Application
import android.app.Notification
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.Intent
import android.os.Process
import android.service.notification.StatusBarNotification
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Messages' reply goes only through a notification its caller still accepts. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class ReplyThroughTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val fired = ArrayList<Notification.Action>()

    private fun sbn(reply: Boolean = true): StatusBarNotification {
        val intent = PendingIntent.getBroadcast(context, 0, Intent("reply").setPackage(context.packageName), PendingIntent.FLAG_MUTABLE)
        val action = Notification.Action.Builder(null, "Reply", intent).addRemoteInput(RemoteInput.Builder("text").build())
            .setSemanticAction(Notification.Action.SEMANTIC_ACTION_REPLY).build()
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info)
            .apply { if (reply) addAction(action) }.build()
        @Suppress("DEPRECATION")
        return StatusBarNotification("com.whatsapp", "com.whatsapp", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    private fun reply(sbn: StatusBarNotification?, isFor: (StatusBarNotification) -> Boolean) =
        NotificationsFeature.replyThrough(sbn, isFor) { fired += it; true }

    @Test fun aNotificationItsCallerRejectsTakesNoReply() {
        assertFalse(reply(sbn()) { false })
        assertEquals("its reply action never fires", 0, fired.size)
    }

    @Test fun aNotificationThatIsGoneOrHasNoReplyTakesNone() {
        assertFalse(reply(null) { true })
        assertFalse(reply(sbn(reply = false)) { true })
        assertEquals(0, fired.size)
    }

    @Test fun anAcceptedOneRepliesThroughItsOwnReplyAction() {
        assertTrue(reply(sbn()) { true })
        assertEquals("Reply", fired.single().title)
    }
}
