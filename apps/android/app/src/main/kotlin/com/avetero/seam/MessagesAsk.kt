// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.avetero.seam.feature.messages.MessagesFeature

/**
 * Messages' one-time ask on the phone, the first time the computer asks for conversations: Allow or
 * Not now from the notification, and tapping it opens Messages' settings, which offer the same Allow.
 * Not now leaves Messages held back; nothing is read or sent until Allow.
 */
class MessagesAsk : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == ALLOW) (context.applicationContext as SeamApplication).session.feature<MessagesFeature>().allow()
        cancel(context)
    }

    companion object {
        private const val ALLOW = "com.avetero.seam.messages.ALLOW"
        private const val NOT_NOW = "com.avetero.seam.messages.NOT_NOW"
        private const val CHANNEL = "requests"
        private const val NOTIFICATION_ID = 4

        fun post(context: Context, computer: String) {
            val nm = context.getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Requests from your computer", NotificationManager.IMPORTANCE_DEFAULT))
            fun action(title: String, action: String, code: Int) = Notification.Action.Builder(
                null, title,
                PendingIntent.getBroadcast(context, code, Intent(context, MessagesAsk::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT),
            ).build()
            val open = PendingIntent.getActivity(
                context, 0, Intent(context, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_MESSAGES, true),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            runCatching {
                nm.notify(
                    NOTIFICATION_ID,
                    Notification.Builder(context, CHANNEL)
                        .setSmallIcon(R.drawable.ic_seam_mark)
                        .setContentTitle("Show your texts and chats on $computer?")
                        .setContentText("Nothing from your texts or chats leaves this phone until you allow it")
                        .setStyle(Notification.BigTextStyle().bigText("Nothing from your texts or chats leaves this phone until you allow it"))
                        .setContentIntent(open)
                        .setAutoCancel(true)
                        .addAction(action("Allow", ALLOW, 1))
                        .addAction(action("Not now", NOT_NOW, 2))
                        .build(),
                )
            }
        }

        fun cancel(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)
    }
}
