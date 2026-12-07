// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

/**
 * What a pause costs Messages, however it's heard of: every picture kept goes, and the computer gets
 * everything again once Seam isn't paused, since what was sent just before may never have left. Run
 * on Messages' worker, so it's in order with what else goes.
 */
internal class Pauses(
    private val held: Held,
    private val pausedNow: () -> Boolean,
    private val dropPictures: () -> Unit,
    private val catchUp: () -> Unit,
) {
    /** The settings showed a pause: heard of only once it was over (a timed one ran out), nothing else will look. */
    fun paused() {
        dropPictures()
        held.paused()
        if (!pausedNow()) catchUp()
    }

    /** Seam resumed: there was a pause, whether or not [paused] came first, or at all. */
    fun resumed() {
        dropPictures()
        held.resumed()
        catchUp()
    }
}
