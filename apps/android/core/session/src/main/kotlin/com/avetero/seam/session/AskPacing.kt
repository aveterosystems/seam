// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

/**
 * How often the phone may show an ask the computer raises (Messages, Files): once by itself, then only when the user
 * asks for it there, at once the first time and after a gap that doubles each time, so a computer can't make the
 * phone ring on and on.
 */
class AskPacing(
    /** How often it was shown. One still waiting from before Seam last stopped counts as 1. */
    private var asks: Int = 0,
    private val now: () -> Long = System::currentTimeMillis,
) {
    private var askedAt = 0L

    /** It may be shown now. [again]: the user asked for it on the computer. */
    fun mayShow(again: Boolean): Boolean = asks == 0 || (again && now() - askedAt >= gap(asks))

    fun shown() {
        askedAt = now()
        asks++
    }

    /** A new ask, or a new computer, starts over. */
    fun reset() {
        asks = 0
    }

    companion object {
        /** The least time before the third showing; each one after waits twice as long, up to [MAX_MS]: a computer that asks without end gets a dozen on the first day, then one a day. */
        const val FIRST_MS = 30_000L
        const val MAX_MS = 24 * 3_600_000L

        /** How long after the last showing the next may come, after [asks] of them. */
        fun gap(asks: Int): Long = if (asks <= 1) 0 else minOf(FIRST_MS shl minOf(asks - 2, 12), MAX_MS)
    }
}
