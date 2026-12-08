// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.app.Notification
import android.app.Person
import android.os.Process
import android.service.notification.StatusBarNotification
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.session.SessionApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import android.Manifest
import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import org.robolectric.annotation.Config
import java.util.concurrent.CountDownLatch
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit

/** Turning Messages off on the phone, driven through the feature: consent goes, nothing is kept, and the computer drops everything. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class MessagesFeatureTest {
    private val context: Application = RuntimeEnvironment.getApplication()

    private class FakeSession : SessionApi {
        @Volatile var paused = false
        /** Set, the next send waits for it: the worker is held there. */
        @Volatile var hold: CountDownLatch? = null
        @Volatile var holding = CountDownLatch(1)
        val sent = CopyOnWriteArrayList<MessageSync>()
        override fun send(payload: Payload) {
            hold?.let { hold = null; holding.countDown(); it.await(10, TimeUnit.SECONDS) }
            if (payload.hasMessageSync()) sent += payload.messageSync
        }
        override fun pausedNow() = paused
    }

    private val session = FakeSession()

    private fun feature(sms: Boolean = false, on: Context = context) = MessagesFeature(on, session, smsAvailable = sms, notifications = NotificationsFeature(context, session))

    /** Messages' prefs as they'd be on disk after each write: where Seam could stop. */
    private val written = CopyOnWriteArrayList<Map<String, *>>()

    /**
     * The app's context, but each write to Messages' prefs or its apps' (their "apps" key) is recorded in
     * [written] once it's made, as both files then stand.
     */
    private val recording = object : ContextWrapper(context) {
        override fun getApplicationContext(): Context = this
        private fun both(): Map<String, *> =
            HashMap(super.getSharedPreferences("messages", 0).all) + super.getSharedPreferences("message-apps", 0).all
        override fun getSharedPreferences(name: String, mode: Int): SharedPreferences {
            val real = super.getSharedPreferences(name, mode)
            if (name != "messages" && name != "message-apps") return real
            return object : SharedPreferences by real {
                override fun edit(): SharedPreferences.Editor {
                    val e = real.edit()
                    return object : SharedPreferences.Editor by e {
                        override fun commit() = e.commit().also { written += both() }
                        override fun apply() { e.apply(); written += both() }
                        override fun putBoolean(key: String?, value: Boolean) = also { e.putBoolean(key, value) }
                        override fun putString(key: String?, value: String?) = also { e.putString(key, value) }
                        override fun putInt(key: String?, value: Int) = also { e.putInt(key, value) }
                        override fun putLong(key: String?, value: Long) = also { e.putLong(key, value) }
                        override fun putStringSet(key: String?, values: MutableSet<String>?) = also { e.putStringSet(key, values) }
                        override fun remove(key: String?) = also { e.remove(key) }
                        override fun clear() = also { e.clear() }
                    }
                }
            }
        }
    }

    private fun chat(text: String = "Lunch Sunday?", at: Long = 1_000): StatusBarNotification {
        val jo = Person.Builder().setName("Jo Lee").build()
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
            .addMessage(Notification.MessagingStyle.Message(text, at, jo))
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style).build()
        @Suppress("DEPRECATION")
        return StatusBarNotification("com.whatsapp", "com.whatsapp", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    /** The computer asked and the user allowed it, then a chat came: Messages is set up, with a chat kept. */
    private fun setUp(f: MessagesFeature) {
        f.receive(Payload.newBuilder().setMessageRequest(com.avetero.seam.protocol.v1.MessageRequest.getDefaultInstance()).build(), "mac")
        f.allow()
        f.settle()
        assertTrue(f.asked.value)
        f.posted(chat(), "WhatsApp", canReply = false)
        f.settle()
        assertEquals("the chat went", 1, session.sent.last().threadsCount)
    }

    private fun MessageSync.isDropAll() = full && threadsCount == 0 && !more

    @Test(timeout = 20_000) fun turningOffWithdrawsConsentClearsWhatIsKeptAndTheComputerDropsEverything() {
        val f = feature()
        setUp(f)
        assertTrue(f.apps.value.last.isNotEmpty())
        f.turnOff()
        f.settle()
        assertFalse(f.allowed.value)
        assertFalse(f.asked.value)
        assertTrue("when chats came goes too", f.apps.value.last.isEmpty())
        assertTrue("the computer drops every conversation", session.sent.last().isDropAll())
        // A chat now is neither kept nor sent
        val before = session.sent.size
        f.posted(chat(), "WhatsApp", canReply = false)
        f.settle()
        assertEquals(before, session.sent.size)
        assertTrue(f.apps.value.last.isEmpty())
        // Turning it on again: the computer won't ask again, so everything goes now, and nothing kept from before is in it
        f.allow()
        f.settle()
        assertTrue(f.allowed.value)
        assertTrue(f.asked.value)
        val again = session.sent.last()
        assertTrue(again.full)
        assertEquals("the old chat was forgotten", 0, again.threadsCount)
    }

    /** Texts in this build and both SMS permissions granted: what the phone could share is real, and still none of it goes while off. */
    @Test(timeout = 20_000) fun turnedOffTheRemovalCarriesNoPermissionTheUserGranted() {
        shadowOf(context).grantPermissions(Manifest.permission.READ_SMS, Manifest.permission.SEND_SMS)
        val f = feature(sms = true)
        setUp(f)
        val full = session.sent.first { it.full }
        assertTrue("allowed, the grants go: this test can see them", full.source.sms && full.source.canSendSms)
        f.turnOff()
        f.settle()
        val drop = session.sent.last()
        assertTrue(drop.isDropAll())
        assertTrue("whether this build has texts at all, as before Allow", drop.source.smsAvailable)
        assertFalse(drop.source.sms)
        assertFalse(drop.source.canSendSms)
        // Sent again at the next connection, the same
        f.onConnected(session)
        f.settle()
        assertTrue(session.sent.last().isDropAll())
        assertFalse(session.sent.last().source.sms || session.sent.last().source.canSendSms)
    }

    /** Seam stopping after any one write while turning off leaves Messages as it was, or off with the removal owed and when chats came gone. */
    @Test(timeout = 20_000) fun stoppingPartWayThroughTurningOffNeverLosesTheRemoval() {
        val f = feature(on = recording)
        setUp(f)
        assertTrue("there is activity to wipe", f.apps.value.last.isNotEmpty())
        val from = written.size
        f.turnOff()
        f.settle()
        val during = written.drop(from)
        assertTrue(during.isNotEmpty())
        for (w in during) {
            val activity = ChatApps.fromJson(w["apps"] as String).last
            assertTrue("a stop here leaves Messages on, or off with the removal owed and no activity kept: $w",
                w["asked"] == true || (w["drop_owed"] == true && activity.isEmpty()))
        }
    }

    /** Back on, but Seam stopped before the replacing full sync was handed over: the next start sends it, and only then is the removal done with. */
    @Test(timeout = 20_000) fun aStopBeforeTheFullSyncAfterTurningBackOnSendsItAtTheNextStart() {
        val f = feature()
        setUp(f)
        f.turnOff()
        f.settle()
        // Turning back on: the worker stops inside the full sync's push, as if Seam were killed there
        val stuck = CountDownLatch(1)
        session.hold = stuck
        try {
            f.allow()
            assertTrue(session.holding.await(5, TimeUnit.SECONDS))
            val g = feature()
            assertTrue("the consent was saved before the stop", g.allowed.value)
            val count = session.sent.size
            g.onConnected(session)
            g.settle()
            val after = session.sent.drop(count)
            // On, so a full sync here is the replacing one (with nothing kept from before, it's empty too)
            assertTrue("the replacing full sync goes", after.any { it.full })
            // Done with now: the next connection sends neither the removal nor everything again
            val again = session.sent.size
            g.onConnected(session)
            g.settle()
            assertTrue(session.sent.drop(again).none { it.full })
        } finally {
            stuck.countDown()
        }
    }

    /** A notification already showing when the listener connects, while paused: Messages doesn't open it; unpaused, it does. */
    @Test(timeout = 20_000) fun seenWhilePausedOpensNothing() {
        val f = feature()
        var reads = 0
        val n = chat()
        @Suppress("DEPRECATION")
        val showing = object : StatusBarNotification("com.whatsapp", "com.whatsapp", 8, null, Process.myUid(), 0, 0, n.notification, Process.myUserHandle(), 1_000) {
            override fun getNotification(): Notification { reads++; return super.getNotification() }
        }.also { reads = 0 }
        session.paused = true
        f.seen(showing, "WhatsApp")
        assertEquals(0, reads)
        assertTrue(f.apps.value.seen.none { it.id == "com.whatsapp" })
        session.paused = false
        f.seen(showing, "WhatsApp")
        assertTrue(reads > 0)
        assertTrue(f.apps.value.seen.any { it.id == "com.whatsapp" })
    }

    @Test(timeout = 20_000) fun theRemovalIsOwedWhilePausedAndAcrossARestartAndResentUntilANewAllow() {
        val f = feature()
        setUp(f)
        session.paused = true
        f.turnOff()
        f.settle()
        assertFalse("nothing goes while paused", session.sent.last().isDropAll())
        // Seam stops; a new process comes up unpaused and reaches the computer
        session.paused = false
        val g = feature()
        g.onConnected(session)
        g.settle()
        assertTrue(session.sent.last().isDropAll())
        // The outbox is memory only: it goes again at each connection while Messages stays off
        val count = session.sent.size
        g.onConnected(session)
        g.settle()
        assertEquals(count + 1, session.sent.size)
        assertTrue(session.sent.last().isDropAll())
    }

    @Test(timeout = 20_000) fun offOnOffWhilePausedStillDropsEverything() {
        val f = feature()
        setUp(f)
        session.paused = true
        f.turnOff()
        f.allow()
        f.turnOff()
        f.settle()
        session.paused = false
        f.onResumed(session)
        f.settle()
        assertFalse(f.allowed.value)
        assertTrue(session.sent.last().isDropAll())
    }

    @Test(timeout = 20_000) fun anAllowGivenWhilePausedAfterTurningOffGoesFirstAtTheResume() {
        val f = feature()
        setUp(f)
        session.paused = true
        f.turnOff()
        f.allow()
        f.settle()
        session.paused = false
        f.onResumed(session)
        f.settle()
        assertTrue(f.asked.value)
        val last = session.sent.last()
        assertTrue(last.full)
        // Not owed any more: the next connection sends no removal
        val count = session.sent.size
        f.onConnected(session)
        f.settle()
        assertTrue(session.sent.drop(count).none { it.isDropAll() })
    }

    @Test(timeout = 20_000) fun aChatQueuedBeforeTurningOffIsNeverKept() {
        val f = feature()
        setUp(f)
        // The worker is held in a send; a turn-off and then a chat queue behind it, the chat having passed its first check
        session.hold = CountDownLatch(1)
        val release = session.hold!!
        f.posted(chat("Or Saturday?", 2_000), "WhatsApp", canReply = false)
        assertTrue(session.holding.await(5, TimeUnit.SECONDS))
        f.turnOff()
        f.posted(chat("Saturday it is", 3_000), "WhatsApp", canReply = false)
        release.countDown()
        f.settle()
        assertTrue(f.apps.value.last.isEmpty())
        f.allow()
        f.settle()
        assertEquals("nothing from before the turn-off was kept", 0, session.sent.last().threadsCount)
    }
}
