// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CrashesTest {
    @Test fun aCrashIsWrittenDownByTypeAndPlaceNeverItsMessage() {
        val e = IllegalStateException("clipboard said: my bank PIN 4821", RuntimeException("from 555-1234"))
        val text = Crashes.describe(e, 0)
        assertTrue(text, text.startsWith("previous run crashed at 1970-01-01T00:00:00Z: java.lang.IllegalStateException\n  at com.avetero.seam.CrashesTest"))
        assertTrue(text, text.contains("\ncaused by java.lang.RuntimeException\n"))
        assertFalse("a message can hold content (rule 6)", text.contains("4821") || text.contains("555"))
    }
}
