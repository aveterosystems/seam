// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Application
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class FilesAskTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun posted() = shadowOf(context.getSystemService(NotificationManager::class.java)).allNotifications.single()
    private fun intent(action: Int) = shadowOf(posted().actions[action].actionIntent).savedIntent

    @Test fun onlyAllowNamesTheAsk() {
        FilesAsk.post(context, "Mac", "ask-1")
        assertEquals(listOf("Allow", "Not now"), posted().actions.map { it.title.toString() })
        assertEquals("ask-1", intent(0).getStringExtra("ask"))
        assertNull("Not now allows nothing", intent(1).getStringExtra("ask"))
        assertNull("nor does opening Seam", shadowOf(posted().contentIntent).savedIntent.getStringExtra("ask"))
    }

    @Test fun neitherAnswerRunsWhileThePhoneIsLocked() {
        FilesAsk.post(context, "Mac", "ask-1")
        for (a in posted().actions) assertTrue(a.title.toString(), a.isAuthenticationRequired)
    }

    @Test fun noOtherAppCanSendTheAnswer() =
        assertFalse(context.packageManager.getActivityInfo(ComponentName(context, FilesAsk::class.java), 0).exported)

    @Test fun theLineSaysWhatFilesWaitsFor() {
        fun line(on: Boolean = true, permitted: Boolean = true, waiting: Boolean = false, supported: Boolean = true, pause: String? = null) =
            filesLine(on, permitted, "MacBook Pro", waiting, supported, pause)
        assertEquals("On · MacBook Pro", line())
        assertEquals("Off", line(on = false))
        assertEquals("off stays off while paused", "Off", line(on = false, pause = "Paused"))
        assertEquals("Android has to allow it too", line(permitted = false))
        assertEquals("Needs a newer Seam on your computer", line(supported = false))
        assertEquals("Paused", line(pause = "Paused"))
        assertEquals("Your computer is asking to see your files", line(on = false, waiting = true, pause = "Paused"))
    }
}
