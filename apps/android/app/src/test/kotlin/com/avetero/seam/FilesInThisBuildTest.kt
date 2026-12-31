// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FilesInThisBuildTest {
    @Test fun onlyTheBuildWithThePermissionHasFiles() {
        assertTrue(filesIn("full"))
        assertFalse(filesIn("play"))
    }
}
