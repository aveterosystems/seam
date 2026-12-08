// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class MessagesLineTest {
    private fun line(pause: String? = null, allowed: Boolean = true, waiting: Boolean = false, texts: Boolean = true, appsOn: Int = 3, access: Boolean = true, textsInBuild: Boolean = true) =
        messagesLine(asked = true, access = access, texts = texts, appsOn = appsOn, waiting = waiting, allowed = allowed, pause = pause, textsInBuild = textsInBuild)

    @Test fun pausedSaysSoAsTheOtherRowsDo() {
        assertEquals("Paused · until 05:22", line(pause = "Paused · until 05:22"))
        assertEquals("texts only, paused", "Paused · until 05:22", line(pause = "Paused · until 05:22", access = false))
        assertEquals("off stays off while paused", "Off", line(pause = "Paused · until 05:22", allowed = false))
        assertEquals("the computer's ask still waits for Allow", "Your computer is asking for your texts and chats", line(pause = "Paused · until 05:22", waiting = true, allowed = false))
    }

    @Test fun thePlayBuildsAskIsForChatsOnly() =
        assertEquals("Your computer is asking for your chats", line(waiting = true, allowed = false, textsInBuild = false))

    @Test fun pausedNoChatsGoToMessages() {
        val on = listOf("com.whatsapp", "com.google.android.apps.messaging")
        assertEquals(on.toSet(), carriedApps(on, sending = true, access = true, paused = false))
        assertEquals("paused: none, so Computer notifications doesn't say they go", emptySet<String>(), carriedApps(on, sending = true, access = true, paused = true))
        assertEquals(emptySet<String>(), carriedApps(on, sending = true, access = false, paused = false))
        assertEquals(emptySet<String>(), carriedApps(on, sending = false, access = true, paused = false))
    }

    @Test fun turnedOffIsOff() = assertEquals("Off", line(allowed = false))

    @Test fun chatsOnTextsOffSaysSo() {
        assertEquals("On · chats only, texts off", line(texts = false))
        assertEquals("the Play build has no texts to be off", "On · 3 chat apps", line(texts = false, textsInBuild = false))
        assertEquals("On · texts and 3 chat apps", line())
    }

    @Test fun withNothingAllowedThePlayBuildAsksOnlyForChats() {
        assertEquals("On · needs texts or Notifications and chats", line(texts = false, access = false))
        assertEquals("On · needs Notifications and chats", line(texts = false, access = false, textsInBuild = false))
    }

    @Test fun anAppsLastChatIsCoarseAndRelative() {
        val london = SystemTime(ZoneId.of("Europe/London"))
        val now = LocalDateTime.parse("2026-11-02T14:00:00").atZone(ZoneId.of("Europe/London")).toInstant().toEpochMilli()
        assertEquals("No chats yet", lastChatLine(null, now, london))
        assertEquals("Last chat 2 min ago", lastChatLine(now - 2 * 60_000L - 10_000, now, london))
        assertEquals("Last chat yesterday at 14:00", lastChatLine(now - 24 * 3_600_000L, now, london))
    }
}
