// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

import android.service.notification.StatusBarNotification

/** Where chat apps' notifications go to become conversations (Messages). Main thread. */
interface ChatSink {
    /** A notification from an app the user turned On. */
    fun posted(sbn: StatusBarNotification, appName: String, canReply: Boolean)

    fun removed(key: String)
}
