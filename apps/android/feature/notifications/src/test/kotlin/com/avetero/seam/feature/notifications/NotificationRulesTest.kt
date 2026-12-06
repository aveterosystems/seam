// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NotificationRulesTest {
    private val msg = Posted(key = "k", app = "com.whatsapp", title = "Alice", text = "On my way")

    @Test fun mirrorsAMessageOnceAndItsUpdates() {
        val r = NotificationRules("com.avetero.seam")
        assertEquals(Mirror.Full, r.decide(msg))
        assertEquals("a re-post with the same words", Mirror.Skip, r.decide(msg))
        assertEquals("a new message on the same key", Mirror.Full, r.decide(msg.copy(text = "Here")))
    }

    @Test fun anUpdateTheAppMarkedAlertOnceIsNotABannerAgain() {
        val r = NotificationRules("x")
        assertEquals(Mirror.Full, r.decide(msg.copy(alertOnce = true)))
        assertEquals("e.g. the app adding your own reply", Mirror.Skip, r.decide(msg.copy(text = "You: ok", alertOnce = true)))
    }

    @Test fun skipsWhatIsNotNews() {
        val r = NotificationRules("com.avetero.seam")
        assertEquals(Mirror.Skip, r.decide(msg.copy(app = "com.avetero.seam")))
        assertEquals(Mirror.Skip, r.decide(msg.copy(ongoing = true)))
        assertEquals(Mirror.Skip, r.decide(msg.copy(groupSummary = true)))
        assertEquals(Mirror.Skip, r.decide(msg.copy(media = true)))
        assertEquals(Mirror.Skip, r.decide(msg.copy(silent = true)))
        assertEquals(Mirror.Skip, r.decide(msg.copy(title = " ", text = "")))
    }

    @Test fun secretOnTheLockScreenIsTitleOnly() {
        assertEquals(Mirror.TitleOnly, NotificationRules("x").decide(msg.copy(secret = true)))
    }

    @Test fun followsTheAppsSetting() {
        assertEquals(Mirror.Skip, NotificationRules("x").decide(msg, AppMode.Off))
        assertEquals(Mirror.TitleOnly, NotificationRules("x").decide(msg, AppMode.TitleOnly))
    }

    @Test fun sr_19_01_theMacMayActOnlyOnWhatItWasSent() {
        val r = NotificationRules("x")
        assertFalse("never sent: an app the user kept off the Mac", r.mirrored("k"))
        r.decide(msg.copy(app = "com.authenticator"), AppMode.Off)
        assertFalse("an Off app's notification is never actionable", r.mirrored("k"))
        r.decide(msg)
        assertTrue(r.mirrored("k"))
        r.removed("k")
        assertFalse("gone from the phone", r.mirrored("k"))
    }

    @Test fun onlyMirroredRemovalsReachTheMac() {
        val r = NotificationRules("x")
        assertFalse(r.removed("k"))
        r.decide(msg)
        assertTrue(r.removed("k"))
        assertFalse("once", r.removed("k"))
        assertEquals("and it can come back", Mirror.Full, r.decide(msg))
    }

    @Test fun sr_19_01_whatTheMacWasSentOutlivesARestartButNotThePairing() {
        var saved = emptyList<String>()
        val r = NotificationRules("x") { saved = it }
        r.decide(msg)
        r.decide(msg.copy(key = "gone"))
        r.removed("gone")
        assertEquals(listOf("k"), saved)
        val again = NotificationRules("x", saved) { saved = it }
        assertTrue("the Mac may still reply to it", again.mirrored("k"))
        assertFalse(again.mirrored("gone"))
        assertEquals("its words weren't kept: a re-post goes again", Mirror.Full, again.decide(msg))
        again.clear()
        assertFalse("a new Mac acts on nothing the old one was sent", again.mirrored("k"))
        assertEquals(emptyList<String>(), saved)
    }
}
