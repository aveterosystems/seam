// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import com.avetero.seam.protocol.v1.FileChunk
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.protocol.v1.Payload

/** What a feature can do with the session. */
interface SessionApi {
    /** Seal a payload for the paired Mac and send it (or hold it until connected). */
    fun send(payload: Payload)

    /**
     * [send], as long as [still] holds: it's asked again each time this would go, also after waiting for a
     * connection or for a second try. What waits goes with Seam's process. On the session's own thread,
     * where one Mac takes another's place, so an answer to the one before never reaches the next.
     */
    fun send(payload: Payload, still: () -> Boolean) {
        if (still()) send(payload)
    }

    /** Whether the Mac's latest Hello says it takes [capability] now (true if it never said). */
    fun macTakes(capability: String): Boolean = true

    /** Seam is paused on this phone now: a feature captures nothing, not even to send later. */
    fun pausedNow(): Boolean = false

    /** What a feature [Feature.says] changed: the Mac hears it in a Hello, now or when it's next reached. */
    fun saysChanged() {}

    /** Someone is busy on the Mac with what this phone shows: on Same Wi‑Fi the connection stays a few minutes for the next question. */
    fun keepOpen() {}
}

/**
 * The open link a file's data goes on. Its chunks never enter the outbox: a link that closes takes
 * them with it, and the Mac asks again from where it was.
 */
fun interface FileLink {
    /**
     * Waits for the link to have room, so a slow or stuck Mac never makes this phone hold much of a file.
     * Sent only if [still] holds then. False if it wasn't sent, or once that link has closed.
     */
    suspend fun send(chunk: FileChunk, still: () -> Boolean): Boolean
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

    /** How far the Mac lets this phone send a file, and the link to send it on. True if that file is on its way. */
    fun receiveWindow(window: FileWindow, link: FileLink): Boolean = false

    /** The Mac was forgotten: drop anything kept from it. */
    fun reset() {}
}
