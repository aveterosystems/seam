// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.content.Intent
import android.content.IntentFilter
import android.net.Uri

/**
 * The Sent and Delivered reports telephony gives back for a text from the computer: the intent each
 * part's report fires, and the filter Seam's receiver listens with. Built together, as a filter
 * without the intent's data scheme matches none of them, and every text stays Sending.
 */
internal object SendReports {
    const val SENT = "com.avetero.seam.messages.SENT"
    const val DELIVERED = "com.avetero.seam.messages.DELIVERED"
    private const val SCHEME = "seam-text"

    /** The data makes each one distinct: two texts never share a PendingIntent, whatever their codes. */
    fun intent(packageName: String, action: String, clientId: String, part: Int): Intent =
        Intent(action, Uri.parse("$SCHEME://$clientId/$part")).setPackage(packageName)

    fun filter(): IntentFilter = IntentFilter().apply {
        addAction(SENT)
        addAction(DELIVERED)
        addDataScheme(SCHEME)
    }
}
