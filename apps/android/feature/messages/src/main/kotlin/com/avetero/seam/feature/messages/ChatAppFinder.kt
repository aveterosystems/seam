// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import org.xmlpull.v1.XmlPullParser

/**
 * Finds the phone's messaging apps as Android Auto does: an app that reads its chats out in the car
 * says so in its manifest (`com.google.android.gms.car.application`, an XML file with
 * `<uses name="notification"/>`). Only launchable apps, which Seam's manifest may see. Nothing is logged.
 */
object ChatAppFinder {
    private const val CAR_APP = "com.google.android.gms.car.application"

    /** The last [find], so a page opens with the list it had while a fresh look runs. */
    @Volatile var found: List<ChatApp> = emptyList()
        private set

    /** Every launchable app but Seam itself, named as the phone names it, by name. Slow: off the main thread. */
    fun launchable(context: Context): List<ChatApp> {
        val pm = context.packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        return pm.queryIntentActivities(launcher, 0).map { it.activityInfo.applicationInfo }
            .filter { it.packageName != context.packageName }.distinctBy { it.packageName }
            .map { ChatApp(it.packageName, pm.getApplicationLabel(it).toString()) }.sortedBy { it.name.lowercase() }
    }

    /** The launchable apps that carry chats to Android Auto. Slow: off the main thread. */
    fun find(context: Context): List<ChatApp> {
        val pm = context.packageManager
        return launchable(context).filter { app -> runCatching { carriesChats(pm, pm.getApplicationInfo(app.id, PackageManager.GET_META_DATA)) }.getOrDefault(false) }
            .also { found = it }
    }

    private fun carriesChats(pm: PackageManager, info: ApplicationInfo): Boolean {
        val id = info.metaData?.getInt(CAR_APP, 0) ?: 0
        if (id == 0) return false
        val xml = pm.getResourcesForApplication(info).getXml(id)
        return try { usesNotifications(xml) } finally { xml.close() }
    }

    /**
     * An Android Auto app description that reads out notifications (`<uses name="notification"/>`), and is no
     * full-screen car app (`projection`): Maps and the Google app read out their own notifications too.
     */
    fun usesNotifications(xml: XmlPullParser): Boolean {
        val uses = HashSet<String>()
        while (true) {
            when (xml.next()) {
                XmlPullParser.END_DOCUMENT -> return "notification" in uses && "projection" !in uses
                XmlPullParser.START_TAG -> if (xml.name == "uses") xml.getAttributeValue(null, "name")?.let(uses::add)
            }
        }
    }
}
