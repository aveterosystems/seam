// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

import android.service.notification.StatusBarNotification

/** Where chat apps' notifications go to become conversations (Messages). Main thread. */
interface ChatSink {
    /** Any app's notification, a conversation or not: the sink applies its own rules. */
    fun posted(sbn: StatusBarNotification, appName: String, canReply: Boolean)

    /** A notification already up when the listener connects: its app may be a messaging app to list. */
    fun seen(sbn: StatusBarNotification, appName: String)

    fun removed(key: String)
}
