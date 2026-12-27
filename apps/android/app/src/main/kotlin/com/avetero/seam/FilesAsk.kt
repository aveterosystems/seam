// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import com.avetero.seam.feature.files.FilesFeature

/**
 * Files' one-time ask on the phone, the first time the computer looks: Allow turns it on in Seam,
 * then opens Android's own page for "All files access", which has no pop-up. An activity, not a
 * receiver, since only something on screen may open that page. Allow needs the phone unlocked, and
 * names the ask it answers, so one left from a computer since forgotten does nothing.
 */
class FilesAsk : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val files = (application as SeamApplication).session.feature<FilesFeature>()
        if (savedInstanceState == null && files.allow(intent.getStringExtra(ASK).orEmpty()) && !files.hasPermission()) openPermission(this)
        cancel(this)
        finish()
    }

    companion object {
        private const val ASK = "ask"
        private const val CHANNEL = "requests"
        private const val NOTIFICATION_ID = 5
        // Each its own: PendingIntents that differ only by an extra are otherwise one and the same
        private const val CODE = 5
        private const val NOT_NOW_CODE = 6
        private const val OPEN_CODE = 7

        fun post(context: Context, computer: String, ask: String) {
            val nm = context.getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(NotificationChannel(CHANNEL, "Requests from your computer", NotificationManager.IMPORTANCE_DEFAULT))
            val allow = PendingIntent.getActivity(
                context, CODE, Intent(context, FilesAsk::class.java).putExtra(ASK, ask),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            // Answers nothing, only puts the ask away; Seam's Files page keeps offering it
            val notNow = PendingIntent.getActivity(
                context, NOT_NOW_CODE, Intent(context, FilesAsk::class.java),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val open = PendingIntent.getActivity(
                context, OPEN_CODE, Intent(context, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_FILES, true),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            runCatching {
                nm.notify(
                    NOTIFICATION_ID,
                    Notification.Builder(context, CHANNEL)
                        .setSmallIcon(R.drawable.ic_seam_mark)
                        .setContentTitle("Show your files on $computer?")
                        .setContentText(filesAskLine)
                        .setStyle(Notification.BigTextStyle().bigText(filesAskLine))
                        .setContentIntent(open)
                        .setAutoCancel(true)
                        .addAction(Notification.Action.Builder(null, "Allow", allow).setAuthenticationRequired(true).build())
                        .addAction(Notification.Action.Builder(null, "Not now", notNow).setAuthenticationRequired(true).build())
                        .build(),
                )
            }
        }

        fun cancel(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)

        /** Android's page for this app, or its list of apps if it has no page for one. */
        fun openPermission(context: Context) {
            val mine = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.fromParts("package", context.packageName, null))
            runCatching { context.startActivity(mine) }
                .recoverCatching { context.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)) }
        }
    }
}
