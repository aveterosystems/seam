// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.ReplyKind
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Whether a connection is worth having now (CONTRIBUTING rule 8): it's held only
 * while it's cheap (screen on, charging) or needed (activity in the last [IDLE_MS], or whatever the
 * session says it needs). This decides; the session opens and closes the links. When an activity
 * window ends it calls [onWindowEnd] on [scope], the session's single thread.
 */
internal class Wakefulness(
    private val scope: CoroutineScope,
    private val now: () -> Long,
    /** Screen, charging or the activity window changed: the CPU plan may change with them. */
    private val onChanged: () -> Unit = {},
    private val onWindowEnd: () -> Unit,
) {
    var screenOn = true
        private set
    var charging = false
        private set
    /** The connection is wanted until then: [IDLE_MS] after the last thing it carried, longer for a reply window. */
    private var activeUntil = now() + IDLE_MS
    private var idle: Job? = null
    /** Until then, a sync with no marks of its own is the middle of an answer split into pieces. */
    private var answeringUntil = 0L

    /** On: a fresh activity window, so a Mac copy is there before you can paste. */
    fun setScreenOn(on: Boolean) {
        screenOn = on
        if (on) touch()
        onChanged()
    }

    fun setCharging(on: Boolean) {
        charging = on
        onChanged()
    }

    /** When the idle check must run, if only the activity window keeps the connection; null while it's cheap. */
    fun idleCheckAt(): Long? = if (screenOn || charging) null else activeUntil

    /** Wanted if the session [needs] it, or it's cheap, or there was activity in the last [IDLE_MS]. */
    fun wanted(needs: () -> Boolean): Boolean = screenOn || charging || needs() || now() < activeUntil

    /** How long the activity window has left, for the trace. */
    fun activeFor(): Long = activeUntil - now()

    fun touch(windowMs: Long = IDLE_MS) {
        activeUntil = maxOf(activeUntil, now() + windowMs)
        scheduleIdleCheck()
        onChanged()
    }

    /**
     * After carrying [payload]: a reply window if the Mac may answer it. An answer split into pieces
     * marks only its first (full) and last (answers): the pieces between are the answer too, never a new text.
     */
    fun touchAfter(payload: Payload) {
        val t = now()
        val middle = payload.hasMessageSync() && t < answeringUntil
        if (payload.hasMessageSync()) {
            val s = payload.messageSync
            // Its pieces go one after another: a minute is ample, and a last piece never sent can't hold this for long
            answeringUntil = when {
                s.hasAnswers() -> 0L
                s.full -> t + IDLE_MS
                else -> answeringUntil
            }
        }
        touch(if (middle) IDLE_MS else windowFor(payload, t))
    }

    /**
     * Look again when the activity window ends, if it hasn't. A queued copy that can't go yet is
     * retried by the reconnect backoff, never by a timer: rescheduling for 0 ms spins (SR-8-01)
     */
    fun keepWatching() {
        if (!screenOn && !charging && activeUntil > now()) scheduleIdleCheck()
    }

    private fun scheduleIdleCheck() {
        idle?.cancel()
        idle = scope.launch {
            delay((activeUntil - now()).coerceAtLeast(0))
            onWindowEnd() // the end of an activity window is only ever a reason to close
        }
    }

    companion object {
        /** How long a connection stays after the last thing it carried, when nothing else wants it. */
        const val IDLE_MS = 60_000L
        /** After a notification you can reply to: long enough that a reply from the Mac needs no push. */
        const val REPLY_WINDOW_MS = 5 * 60_000L
        /** How long before the idle check a sleeping CPU is woken; from then on it's held awake. */
        const val CPU_WAKE_BEFORE_MS = IDLE_MS
        /** The longest the CPU is ever held awake for an idle check: a minute plus a margin. */
        const val CPU_HOLD_MS = CPU_WAKE_BEFORE_MS + 5_000L

        /**
         * A text that arrived in the last [FRESH_MS] the computer can answer: the reply goes at once,
         * not when the phone next wakes. Not for an answer to the computer's ask (older messages, or
         * everything), nor a change to an old text (read on the phone, a status): nothing new to answer.
         * Nor a group's: with every app's chats here, a busy group would keep the phone connected.
         */
        fun windowFor(payload: Payload, now: Long): Long = when {
            payload.hasNotification() && payload.notification.canReply -> REPLY_WINDOW_MS
            payload.hasMessageSync() && !payload.messageSync.full && !payload.messageSync.hasAnswers() &&
                payload.messageSync.threadsList.any { t ->
                    val last = t.messagesList.lastOrNull()
                    // Not from the future either (a clock put back): only a text from the last two minutes, and
                    // the conversation's newest (a page of older ones, even recent, is an answer, not a new text)
                    !t.group && t.reply != ReplyKind.REPLY_KIND_UNSPECIFIED && last != null && !last.outgoing && last.at <= now &&
                        now - last.at < FRESH_MS && last.at >= t.updatedAt
                } -> REPLY_WINDOW_MS
            else -> IDLE_MS
        }

        /** How recent an incoming text must be to open the reply window. */
        const val FRESH_MS = 2 * 60_000L
    }
}

/**
 * What the CPU must do so the idle check runs on time with the screen off (CONTRIBUTING rule 8).
 * Android suspends the CPU seconds after the screen goes off, and timers don't run while it's
 * suspended, so a connection would outlive its window. Times are on the session's clock.
 */
sealed interface CpuPlan {
    /** Nothing to do: the screen is on, it's charging, or nothing is open. */
    data object None : CpuPlan

    /** The check is due within a minute: keep the CPU awake until [until], then let go. */
    data class Hold(val until: Long) : CpuPlan

    /** The check is further off: let the CPU sleep, wake it at [at] and call `Session.checkIdle`. */
    data class WakeAt(val at: Long) : CpuPlan
}
