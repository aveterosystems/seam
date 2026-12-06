// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.notifications

/** A posted notification as plain values, so the rules are testable without Android. */
data class Posted(
    val key: String,
    val app: String,
    val title: String,
    val text: String,
    /** Ongoing or a foreground service: a status, not news. */
    val ongoing: Boolean = false,
    /** A group's summary: its children carry the content. */
    val groupSummary: Boolean = false,
    /** Media controls (a later feature, not a banner). */
    val media: Boolean = false,
    /** Below default importance: the phone itself doesn't make a sound or show a banner. */
    val silent: Boolean = false,
    /** The app hides it entirely on the lock screen: the Mac gets only who it is from. */
    val secret: Boolean = false,
    /** The app asked for updates to this notification not to alert again. */
    val alertOnce: Boolean = false,
)

enum class Mirror { Skip, Full, TitleOnly }

/**
 * Which notifications go to the Mac, and which removals the Mac needs to hear about. Main thread only.
 * [saved] and [save] keep the mirrored keys (never their words) across restarts, so the Mac can still
 * act on what it was sent before one.
 */
class NotificationRules(
    private val ownApp: String,
    saved: List<String> = emptyList(),
    private val save: (List<String>) -> Unit = {},
) {
    // What each mirrored key last sent: a re-post with the same words is an update the Mac already shows
    private val mirrored = object : LinkedHashMap<String, String>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, String>) = size > MAX_TRACKED
    }

    init {
        // Their words weren't kept: a re-post after a restart goes to the Mac again
        saved.takeLast(MAX_TRACKED).forEach { mirrored[it] = "" }
    }

    /** Worth a banner at all, whatever the settings: not a status, not Seam's own, not empty. */
    fun news(p: Posted): Boolean =
        p.app != ownApp && !p.ongoing && !p.groupSummary && !p.media && !p.silent && (p.title.isNotBlank() || p.text.isNotBlank())

    fun decide(p: Posted, mode: AppMode = AppMode.On): Mirror {
        if (!news(p) || mode == AppMode.Off) return Mirror.Skip
        val words = p.title + "\u0000" + p.text
        val before = mirrored[p.key]
        if (before == words || (before != null && p.alertOnce)) return Mirror.Skip
        mirrored[p.key] = words
        if (before == null) save(mirrored.keys.toList())
        return if (p.secret || mode == AppMode.TitleOnly) Mirror.TitleOnly else Mirror.Full
    }

    /** The Mac was sent this one and it's still showing: the only notifications the Mac may act on (SR-19-01). */
    fun mirrored(key: String): Boolean = key in mirrored

    /** It left the phone: true if the Mac has it and should drop it too. */
    fun removed(key: String): Boolean = (mirrored.remove(key) != null).also { if (it) save(mirrored.keys.toList()) }

    /** A different Mac, or none: it may act on nothing the last one was sent. */
    fun clear() {
        mirrored.clear()
        save(emptyList())
    }

    companion object {
        const val MAX_TRACKED = 500
    }
}
