// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

/**
 * Which settings bring a pause Messages hasn't settled yet. Each pause counts once, by when it ends,
 * even when the settings are only seen after it ended, since a timed pause that ran out has no resume
 * to settle it.
 */
class PauseWatch {
    private var last = 0L

    fun isNew(pausedUntil: Long): Boolean {
        if (pausedUntil <= 0L) {
            last = 0L
            return false
        }
        if (pausedUntil == last) return false
        last = pausedUntil
        return true
    }
}
