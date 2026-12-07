// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.content.Intent
import android.content.IntentFilter
import android.net.Uri

/**
 * The Sent and Delivered reports telephony gives back for a text or picture from the computer: the
 * intent each report fires, and the filter Seam's receiver listens with. Built together, as a filter
 * without the intent's data scheme matches none of them, and every text stays Sending.
 */
internal object SendReports {
    const val SENT = "com.avetero.seam.messages.SENT"
    const val DELIVERED = "com.avetero.seam.messages.DELIVERED"
    const val MMS_SENT = "com.avetero.seam.messages.MMS_SENT"
    private const val SCHEME = "seam-text"
    private const val MMS_SCHEME = "seam-mms"

    /** The data makes each one distinct: two texts never share a PendingIntent, whatever their codes. */
    fun intent(packageName: String, action: String, clientId: String, part: Int): Intent =
        Intent(action, Uri.parse("$SCHEME://$clientId/$part")).setPackage(packageName)

    /** A picture's MMS: one report, when the system has sent it. */
    fun mmsIntent(packageName: String, clientId: String): Intent =
        Intent(MMS_SENT, Uri.parse("$MMS_SCHEME://$clientId")).setPackage(packageName)

    fun filter(): IntentFilter = IntentFilter().apply {
        addAction(SENT)
        addAction(DELIVERED)
        addAction(MMS_SENT)
        addDataScheme(SCHEME)
        addDataScheme(MMS_SCHEME)
    }
}
