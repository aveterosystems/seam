// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class SendReportsTest {
    @Test fun theReceiverHearsEveryReportOfATextFromTheComputer() {
        val filter = SendReports.filter()
        for (action in listOf(SendReports.SENT, SendReports.DELIVERED)) for (part in 0..2) {
            val i = SendReports.intent("com.avetero.seam.full", action, "c1f0e2", part)
            assertTrue("$action part $part", filter.match(i.action, i.type, i.scheme, i.data, i.categories, "test") >= 0)
        }
        val mms = SendReports.mmsIntent("com.avetero.seam.full", "c1f0e2")
        assertTrue("MMS sent", filter.match(mms.action, mms.type, mms.scheme, mms.data, mms.categories, "test") >= 0)
    }
}
