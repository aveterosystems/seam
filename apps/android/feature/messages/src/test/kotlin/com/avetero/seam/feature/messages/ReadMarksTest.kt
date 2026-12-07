// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertEquals
import org.junit.Test

class ReadMarksTest {
    private val disk = HashMap<String, Long>()
    private val marks = ReadMarks({ disk[it] ?: 0 }, { id, at -> disk[id] = at })

    @Test fun aChatsReadMarkNeverReachesDiskAndIsForgottenOnReset() {
        marks.read("app:com.whatsapp:Jo Lee", through = 20, now = 40)
        assertEquals(20L, marks.through("app:com.whatsapp:Jo Lee"))
        assertEquals("nothing with a chat's names is written", emptyMap<String, Long>(), disk)
        marks.clear()
        assertEquals(0L, marks.through("app:com.whatsapp:Jo Lee"))
    }

    @Test fun anSmsThreadsReadMarkIsKeptOnDisk() {
        marks.read("sms:7", through = 20, now = 40)
        assertEquals(mapOf("sms:7" to 20L), disk)
        marks.clear()
        assertEquals("kept across a reset of what's in memory", 20L, marks.through("sms:7"))
        marks.read("sms:7", through = 10, now = 40)
        assertEquals("never back", 20L, marks.through("sms:7"))
    }

    @Test fun onlySmsIdsGoToDisk() {
        for (id in listOf("app:x:y", "new:1", "", "smsx:1", "SMS:1")) {
            marks.read(id, through = 5, now = 9)
        }
        assertEquals(emptyMap<String, Long>(), disk)
    }
}
