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
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The pause sheet's "Nothing is read or sent": a notification posted while paused is dropped before anything of it is read or noted, by banners or by Messages. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class PausedReadsNothingTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    /** The session's pause, as `Session.pause(until)` holds it; 0 when not paused. */
    private var pausedUntil = 0L
    private val sent = ArrayList<Payload>()
    private val feature = NotificationsFeature(context, object : SessionApi {
        override fun send(payload: Payload) { sent += payload }
        override fun pausedNow() = pausedUntil > System.currentTimeMillis()
    })
    private val chats = ArrayList<StatusBarNotification>()
    /** Each time anything opened the notification itself: its title, text, extras and actions are all behind this. */
    private var reads = 0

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
        return object : StatusBarNotification("com.bank", "com.bank", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000) {
            override fun getNotification(): Notification { reads++; return super.getNotification() }
        }.also { reads = 0 } // building it reads it; only what comes after counts
    }

    private val ranking: RankingMap = RankingMap::class.java.getDeclaredConstructor(Array<Ranking>::class.java)
        .apply { isAccessible = true }.newInstance(arrayOf<Ranking>())

    /**
     * Every pause is `Session.pause(until)`, so they differ only in when they end: Pause's timed choices,
     * until tomorrow morning, no end time (also the quick tile's), and the computer's Control.Pause (at most
     * a few hours, its own test in the session).
     */
    private val pauses = System.currentTimeMillis().let { now ->
        mapOf("timed" to now + 30 * 60_000L, "until tomorrow" to now + 18 * 3_600_000L, "no end" to Long.MAX_VALUE, "the computer's" to now + 2 * 3_600_000L)
    }

    private fun nothingRead(kind: String) {
        feature.posted(sbn(), ranking)
        assertEquals("$kind: its content is never opened", 0, reads)
        assertTrue("$kind: Messages isn't handed it", chats.isEmpty())
        assertTrue("$kind: nothing goes", sent.none { it.hasNotification() })
        assertTrue("$kind: not even its app is noted", feature.prefs.value.apps.none { it.id == "com.bank" })
    }

    /** The session's pause: the first half of the early return. */
    @Test fun whilePausedNothingOfANotificationIsRead() {
        for ((kind, until) in pauses) {
            pausedUntil = until
            nothingRead(kind)
        }
    }

    /** The pause as the settings hold it, before the session has heard: the other half. */
    @Test fun pausedInTheSettingsOnlyNothingIsReadEither() {
        for ((kind, until) in pauses) {
            feature.pause(until)
            nothingRead(kind)
        }
    }

    /** The listener connecting while paused: the notifications already showing aren't opened either. */
    @Test fun connectingWhilePausedReadsNothingShowing() {
        val service = Robolectric.buildService(MirrorService::class.java).get()
        shadowOf(service).addActiveNotification(sbn()) // built once: building it resets the count
        for ((kind, until) in pauses) {
            pausedUntil = until
            feature.listenerConnected(service)
            assertEquals("$kind (session): nothing showing is opened", 0, reads)
            pausedUntil = 0
            feature.pause(until)
            feature.listenerConnected(service)
            assertEquals("$kind (settings): nothing showing is opened", 0, reads)
            feature.pause(0)
        }
        assertTrue("Messages isn't handed any", chats.isEmpty())
        // Unpaused, the same connection hands them to Messages, which reads them (MessagesFeatureTest)
        feature.listenerConnected(service)
        assertEquals(1, chats.size)
    }

    @Test fun unpausedItIsReadAsBefore() {
        feature.pause(System.currentTimeMillis() - 1) // a pause that has ended
        feature.posted(sbn(), ranking)
        assertTrue("the fixture sees a read", reads > 0)
        assertEquals(1, chats.size)
        assertTrue(feature.prefs.value.apps.any { it.id == "com.bank" })
    }
}
