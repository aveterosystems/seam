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
 * Not now leaves Messages held back; nothing is read or sent until Allow. Allow names the ask it
 * answers, so one left from a computer since forgotten does nothing, and needs the phone unlocked.
 */
class MessagesAsk : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        answer(intent) { (context.applicationContext as SeamApplication).session.feature<MessagesFeature>().allow(it) }
        cancel(context)
    }

    companion object {
        private const val ALLOW = "com.avetero.seam.messages.ALLOW"
        private const val NOT_NOW = "com.avetero.seam.messages.NOT_NOW"
        private const val ASK = "ask"
        private const val CHANNEL = "requests"
        private const val NOTIFICATION_ID = 4
        /** Its own, so the connection notification's MainActivity intent (0) never takes Messages' extra. */
        private const val OPEN_CODE = 3

        /** Only Allow allows, and only for the ask it was posted for. */
        internal fun answer(intent: Intent, allow: (ask: String) -> Unit) {
            if (intent.action == ALLOW) intent.getStringExtra(ASK)?.let(allow)
        }

        fun post(context: Context, computer: String, ask: String) {
            val nm = context.getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Requests from your computer", NotificationManager.IMPORTANCE_DEFAULT))
            fun action(title: String, action: String, code: Int) = Notification.Action.Builder(
                null, title,
                PendingIntent.getBroadcast(
                    context, code, Intent(context, MessagesAsk::class.java).setAction(action).putExtra(ASK, ask),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            ).setAuthenticationRequired(true).build()
            val open = PendingIntent.getActivity(
                context, OPEN_CODE, Intent(context, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_MESSAGES, true),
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
