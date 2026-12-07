// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.Payload
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * Messages' one consent on the phone: until the user allows it, nothing of the phone's texts or chats
 * is read, kept or sent, and nothing the computer asks of Messages is acted on. The computer's first
 * ask for everything is held ([waiting]) and the user is asked once; Allow answers it. Forgetting the
 * computer forgets the consent. Worker thread for [lets], [allow] and [reset].
 */
internal class Consent(allowed: Boolean, waiting: Boolean, private val save: (allowed: Boolean, waiting: Boolean) -> Unit) {
    private val _allowed = MutableStateFlow(allowed)
    private val _waiting = MutableStateFlow(waiting && !allowed)
    val allowed: StateFlow<Boolean> = _allowed
    /** The computer asked for conversations and the user hasn't allowed it yet. */
    val waiting: StateFlow<Boolean> = _waiting

    /** Messages may act on [payload] now. Before Allow nothing may; the first ask for everything is held and [ask]s the user. */
    fun lets(payload: Payload, ask: () -> Unit): Boolean {
        if (_allowed.value) return true
        if (payload.hasMessageRequest() && payload.messageRequest.threadId.isEmpty()) {
            // Asked once: after Not now, Messages' settings keep the Allow, and a reconnect doesn't ask again
            if (!_waiting.value) {
                _waiting.value = true
                save(false, true)
                ask()
            }
        }
        return false
    }

    /** True if the computer's held ask should be answered now. */
    fun allow(): Boolean {
        if (_allowed.value) return false
        val answer = _waiting.value
        _allowed.value = true
        _waiting.value = false
        save(true, false)
        return answer
    }

    fun reset() {
        _allowed.value = false
        _waiting.value = false
        save(false, false)
    }

    companion object {
        /** Saved, or for a phone that already had Messages set up before the consent existed: allowed, so the update doesn't interrupt it. */
        fun initial(saved: Boolean?, setUpBefore: Boolean): Boolean = saved ?: setUpBefore
    }
}
