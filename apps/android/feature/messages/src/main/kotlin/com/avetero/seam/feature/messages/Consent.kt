// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.Payload
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.UUID

/**
 * Messages' one consent on the phone: until the user allows it, nothing of the phone's texts or chats
 * is read, kept or sent, and nothing the computer asks of Messages is acted on. The computer's first
 * ask for everything is held ([waiting]) and the user is asked once; Allow answers it. Forgetting the
 * computer forgets the consent. Each ask has its own id ([ask]): the notification's Allow answers only
 * that ask, so one left from a computer since forgotten can't let the next one in. Worker thread for
 * [lets], [allow] and [reset].
 */
internal class Consent(
    allowed: Boolean,
    /** The waiting ask's id, "" when none. */
    ask: String,
    private val save: (allowed: Boolean, ask: String) -> Unit,
    private val newAsk: () -> String = { UUID.randomUUID().toString() },
    private val now: () -> Long = System::currentTimeMillis,
) {
    /** When the user was last asked, and how often since, so a computer asking again can't make the phone ring on and on. */
    private var askedAt = Long.MIN_VALUE / 2
    private var reasks = 0
    private var ask = if (allowed) "" else ask
    private val _allowed = MutableStateFlow(allowed)
    private val _waiting = MutableStateFlow(this.ask.isNotEmpty())
    val allowed: StateFlow<Boolean> = _allowed
    /** The computer asked for conversations and the user hasn't allowed it yet. */
    val waiting: StateFlow<Boolean> = _waiting

    /**
     * Messages may act on [payload] now. Before Allow nothing may; the first ask for everything is held and [ask]s the user.
     * The user, on the computer, can ask to be asked again (`ask_again`): the same ask shows again, the
     * first time at once, then after a gap that doubles each time ([reaskGap]).
     */
    fun lets(payload: Payload, ask: (id: String) -> Unit): Boolean {
        if (_allowed.value) return true
        if (asksForAll(payload)) {
            // Asked once: after Not now, Messages' settings keep the Allow, and a reconnect doesn't ask again
            if (this.ask.isEmpty()) {
                this.ask = newAsk()
                _waiting.value = true
                save(false, this.ask)
                askedAt = now()
                reasks = 0
                ask(this.ask)
            } else if (payload.messageRequest.askAgain && now() - askedAt >= reaskGap(reasks)) {
                askedAt = now()
                reasks++
                ask(this.ask)
            }
        }
        return false
    }

    /**
     * Allows Messages: from Messages' settings with no [ask], or from the notification for the ask
     * it names, which must be the one waiting (any other is ignored). True if the computer's held ask
     * should be answered now.
     */
    fun allow(ask: String? = null): Boolean {
        if (_allowed.value || (ask != null && ask != this.ask)) return false
        val answer = _waiting.value
        this.ask = ""
        _allowed.value = true
        _waiting.value = false
        save(true, "")
        return answer
    }

    fun reset() {
        ask = ""
        _allowed.value = false
        _waiting.value = false
        save(false, "")
    }

    companion object {
        /** The least time before the second ask the computer raises again; each one after waits twice as long, up to [REASK_MAX_MS]. */
        const val REASK_MS = 30_000L
        const val REASK_MAX_MS = 600_000L

        /** How long after the last ask the computer's next `ask_again` may show it, when it has raised [reasks] already. */
        fun reaskGap(reasks: Int): Long = if (reasks == 0) 0 else minOf(REASK_MS shl minOf(reasks - 1, 10), REASK_MAX_MS)

        /**
         * A held ask for everything gets the answer that it waits for Allow, from a computer that
         * understands it ([ALLOW_CAPABILITY]); an older one hears nothing, as before. Paused, nothing.
         */
        fun saysWaiting(p: Payload, allowed: Boolean, paused: Boolean, macUnderstands: Boolean): Boolean =
            !allowed && asksForAll(p) && !paused && macUnderstands

        /** The computer's Hello lists it when it understands `MessageSource.allow_pending` (core: `messages::ALLOW_CAPABILITY`). */
        const val ALLOW_CAPABILITY = "messages.allow.v1"

        /** The computer's ask for everything: the one held until Allow. */
        fun asksForAll(p: Payload): Boolean = p.hasMessageRequest() && p.messageRequest.threadId.isEmpty()

        /** Saved, or for a phone that already had Messages set up before the consent existed: allowed, so the update doesn't interrupt it. */
        fun initial(saved: Boolean?, setUpBefore: Boolean): Boolean = saved ?: setUpBefore
    }
}
