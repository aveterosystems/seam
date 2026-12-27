// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import com.avetero.seam.protocol.v1.FileChunk
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.protocol.v1.Payload

/** What a feature can do with the session. */
interface SessionApi {
    /** Seal a payload for the paired Mac and send it (or hold it until connected). */
    fun send(payload: Payload)

    /** Whether the Mac's latest Hello says it takes [capability] now (true if it never said). */
    fun macTakes(capability: String): Boolean = true

    /** Seam is paused on this phone now: a feature captures nothing, not even to send later. */
    fun pausedNow(): Boolean = false

    /** What a feature [Feature.says] changed: the Mac hears it in a Hello, now or when it's next reached. */
    fun saysChanged() {}
}

/**
 * The open link a file's data goes on. Its chunks never enter the outbox: a link that closes takes
 * them with it, and the Mac asks again from where it was.
 */
fun interface FileLink {
    /** False once that link has closed. */
    suspend fun send(chunk: FileChunk): Boolean
}

/** A self-contained capability (docs: architecture/app-internals.md). Registered once at startup. */
interface Feature {
    /** The payload cases this feature handles when they arrive from the Mac. */
    val handles: Set<Payload.BodyCase> get() = emptySet()

    /**
     * Added to the capabilities in every Hello, as they are when it's sent: for what the Mac has to
     * know even if this phone was away when it changed. Read from the session's thread.
     */
    val says: List<String> get() = emptyList()

    /** Called each time the Mac becomes reachable. */
    fun onConnected(session: SessionApi) {}

    /** Called when the user ends a pause, connected or not; [onConnected] doesn't come again if still connected. */
    fun onResumed(session: SessionApi) {}

    fun receive(payload: Payload, fromPeer: String) {}

    /** How far the Mac lets this phone send a file, and the link to send it on. */
    fun receiveWindow(window: FileWindow, link: FileLink) {}

    /** The Mac was forgotten: drop anything kept from it. */
    fun reset() {}
}
