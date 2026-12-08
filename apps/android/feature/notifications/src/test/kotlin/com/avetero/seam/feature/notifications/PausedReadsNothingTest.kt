// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

import android.app.Application
import android.app.Notification
import android.os.Process
import android.service.notification.NotificationListenerService.Ranking
import android.service.notification.NotificationListenerService.RankingMap
import android.service.notification.StatusBarNotification
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.session.SessionApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The pause sheet's "Nothing is read or sent": a notification posted while paused is dropped before anything of it is read or noted, by banners or by Messages. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class PausedReadsNothingTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private var paused = true
    private val sent = ArrayList<Payload>()
    private val feature = NotificationsFeature(context, object : SessionApi {
        override fun send(payload: Payload) { sent += payload }
        override fun pausedNow() = paused
    })
    private val chats = ArrayList<StatusBarNotification>()

    init {
        feature.chats = object : ChatSink {
            override fun posted(sbn: StatusBarNotification, appName: String, canReply: Boolean) { chats += sbn }
            override fun seen(sbn: StatusBarNotification, appName: String) { chats += sbn }
            override fun removed(key: String) {}
        }
    }

    private fun sbn(): StatusBarNotification {
        val n = Notification.Builder(context, "x").setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle("Bank").setContentText("Your code is 482913").build()
        @Suppress("DEPRECATION")
        return StatusBarNotification("com.bank", "com.bank", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    private val ranking: RankingMap = RankingMap::class.java.getDeclaredConstructor(Array<Ranking>::class.java)
        .apply { isAccessible = true }.newInstance(arrayOf<Ranking>())

    @Test fun whilePausedNothingOfANotificationIsRead() {
        feature.posted(sbn(), ranking)
        assertTrue("Messages isn't handed it", chats.isEmpty())
        assertTrue(sent.isEmpty())
        assertTrue("not even its app is noted", feature.prefs.value.apps.none { it.id == "com.bank" })
    }

    @Test fun unpausedItIsReadAsBefore() {
        paused = false
        feature.posted(sbn(), ranking)
        assertEquals(1, chats.size)
        assertTrue(feature.prefs.value.apps.any { it.id == "com.bank" })
    }
}
