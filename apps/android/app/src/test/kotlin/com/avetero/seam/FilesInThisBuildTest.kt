// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FilesInThisBuildTest {
    @Test fun aNightlyHasFilesAndAReleaseDoesnt() {
        assertTrue(filesIn("full", "0.6.1-nightly.202612280200", debug = false))
        assertFalse(filesIn("full", "0.6.1", debug = false))
        assertTrue(filesIn("full", "0.6.0", debug = true))
        assertFalse("without the permission, never", filesIn("play", "0.6.1-nightly.202612280200", debug = true))
    }
}
