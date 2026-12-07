// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Application
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class MessagesAskTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun posted() = shadowOf(context.getSystemService(NotificationManager::class.java)).allNotifications.single()

    /** What tapping [action] delivers to the receiver. */
    private fun tap(action: Int): Intent {
        MessagesAsk.post(context, "Mac", "ask-1")
        return shadowOf(posted().actions[action].actionIntent).savedIntent
    }

    private fun answered(intent: Intent) = ArrayList<String>().also { got -> MessagesAsk.answer(intent) { got += it } }

    @Test fun onlyAllowAllowsAndOnlyForItsOwnAsk() {
        assertEquals(listOf("ask-1"), answered(tap(0)))
        assertEquals("Not now", emptyList<String>(), answered(tap(1)))
        assertEquals("an Allow naming no ask", emptyList<String>(), answered(Intent(tap(0)).apply { removeExtra("ask") }))
    }

    @Test fun neitherAnswerRunsWhileThePhoneIsLocked() {
        MessagesAsk.post(context, "Mac", "ask-1")
        assertEquals(2, posted().actions.size)
        for (a in posted().actions) assertTrue(a.title.toString(), a.isAuthenticationRequired)
    }

    @Test fun noOtherAppCanSendTheAnswer() {
        assertFalse(context.packageManager.getReceiverInfo(ComponentName(context, MessagesAsk::class.java), 0).exported)
    }

    @Test fun theConnectionNotificationsHomeIntentIsNotMessages() {
        MessagesAsk.post(context, "Mac", "ask-1")
        // The connection notification's own: Messages' ask must not have made (and so changed) it
        assertNull(PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_NO_CREATE))
        assertNotNull(posted().contentIntent)
    }
}
