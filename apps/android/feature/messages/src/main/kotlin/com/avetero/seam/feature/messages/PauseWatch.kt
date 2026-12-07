// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

/**
 * Which settings bring a pause Messages hasn't settled yet. Each pause counts once, by when it ends,
 * even when the settings are only seen after it ended, since a timed pause that ran out has no resume
 * to settle it, and even across restarts, since the settings keep a pause that ran out.
 */
class PauseWatch(
    /** The pause last settled, as kept across restarts: one that ran out while Seam was stopped is settled once. */
    settled: Long = 0L,
    private val save: (Long) -> Unit = {},
) {
    @Volatile private var last = settled

    /** Whether [pausedUntil] is a pause not yet settled. If so, the caller settles it, then calls [settled]. */
    fun isNew(pausedUntil: Long): Boolean {
        if (pausedUntil <= 0L) {
            if (last != 0L) settled(0L)
            return false
        }
        return pausedUntil != last
    }

    /** The pause ending at [pausedUntil] is settled: it never counts again, in this process or the next. */
    fun settled(pausedUntil: Long) {
        last = pausedUntil
        save(pausedUntil)
    }
}
