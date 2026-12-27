// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import com.avetero.seam.protocol.v1.FileError
import com.avetero.seam.session.AskPacing
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.UUID

/** "Show on your computer": never answered, on, or switched off on the phone. */
enum class FilesSwitch { NotAsked, On, Off }

/**
 * Files' own yes, on top of Android's permission. Until it's given nothing of the phone's files is
 * read. The first time the computer looks, the user is asked once; after that only when the user
 * asks for it on the computer, and less and less often, so a computer can't make the phone ring on
 * and on. Each ask has its id, so an Allow left from a computer since forgotten allows nothing.
 */
internal class FilesConsent(
    saved: FilesSwitch,
    /** The ask still waiting for its answer, "" when none: Android may stop Seam before the user taps Allow. */
    private var ask: String = "",
    /** [now]: on disk before it returns, for a yes that ends. A restart must never bring it back, least of all for the next computer. */
    private val save: (switch: FilesSwitch, ask: String, now: Boolean) -> Unit,
    private val newAsk: () -> String = { UUID.randomUUID().toString() },
    now: () -> Long = System::currentTimeMillis,
) {
    private val _switch = MutableStateFlow(saved)
    val switch: StateFlow<FilesSwitch> = _switch
    private val _waiting = MutableStateFlow(ask.isNotEmpty())
    /** The computer asked, and nobody has answered yet: Seam's own screens offer the same Allow as the notification. */
    val waiting: StateFlow<Boolean> = _waiting
    private val pacing = AskPacing(if (ask.isEmpty()) 0 else 1, now)

    /**
     * Null: go ahead. Otherwise what the computer is told, after [raise] if the user should be asked now.
     * Unless [still], the question is from before the yes ended, or from a computer since forgotten: it
     * gets nothing and asks nothing.
     */
    @Synchronized
    fun refusal(askAgain: Boolean, still: () -> Boolean = { true }, raise: (ask: String) -> Unit): FileError? = when {
        !still() -> FileError.FILE_ERROR_NOT_ALLOWED
        _switch.value == FilesSwitch.On -> null
        _switch.value == FilesSwitch.Off -> FileError.FILE_ERROR_TURNED_OFF
        else -> {
            if (pacing.mayShow(askAgain)) {
                if (ask.isEmpty()) {
                    ask = newAsk()
                    _waiting.value = true
                    save(FilesSwitch.NotAsked, ask, false)
                }
                pacing.shown()
                raise(ask)
            }
            FileError.FILE_ERROR_NOT_ALLOWED
        }
    }

    /** From the notification, only for the [ask] it was posted for. True if that allowed it. */
    @Synchronized
    fun allow(ask: String): Boolean {
        if (ask.isEmpty() || ask != this.ask || _switch.value != FilesSwitch.NotAsked) return false
        set(true)
        return true
    }

    /** The switch in Seam's settings. */
    @Synchronized
    fun set(on: Boolean) = put(if (on) FilesSwitch.On else FilesSwitch.Off)

    /** The computer was forgotten: the next one asks for itself. */
    @Synchronized
    fun reset() {
        pacing.reset()
        put(FilesSwitch.NotAsked)
    }

    private fun put(s: FilesSwitch) {
        ask = ""
        _waiting.value = false
        _switch.value = s
        save(s, "", s != FilesSwitch.On)
    }
}
