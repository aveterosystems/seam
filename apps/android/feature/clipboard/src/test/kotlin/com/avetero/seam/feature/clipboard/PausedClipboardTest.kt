// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.clipboard

import android.app.Application
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.os.Looper
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.session.SessionApi
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

/** Pausing captures nothing: a copy noticed while paused (full build, accessibility on) is never read from the clipboard. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class PausedClipboardTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private var paused = false
    private val sent = ArrayList<String>()
    private val feature = ClipboardFeature(context, object : SessionApi {
        override fun send(payload: Payload) { sent += payload.clipboard.text }
        override fun pausedNow() = paused
    })

    @After fun stop() = AutoClipboard.stop(context)

    /** A copy made just now, stamped with the wall time as Android stamps it (setTimestamp is hidden). */
    private fun copy(text: String) {
        val clipboard = context.getSystemService(ClipboardManager::class.java)
        clipboard.setPrimaryClip(ClipData.newPlainText("", text))
        // Stamped as stored: Robolectric's own stamp is its clock's, not the wall time Android uses
        ClipDescription::class.java.getDeclaredMethod("setTimestamp", Long::class.javaPrimitiveType).invoke(clipboard.primaryClip!!.description, System.currentTimeMillis())
    }

    /** A copy, noticed as [CopyWatcher] notices one, and Seam given focus for the read. */
    private fun copyNoticed(text: String) {
        copy(text)
        AutoClipboard.start(context, feature)
        AutoClipboard.copySeen(context)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(200))
        AutoClipboard.deliver(context)
    }

    @Test fun unpausedACopyIsSent() {
        copyNoticed("see you at 6")
        assertEquals(listOf("see you at 6"), sent)
    }

    @Test fun pausedACopyIsNeverRead() {
        paused = true
        copyNoticed("see you at 6")
        assertTrue(sent.isEmpty())
    }

    @Test fun pausedAfterTheCopyWasNoticedItIsStillNotRead() {
        copy("see you at 6")
        AutoClipboard.start(context, feature)
        AutoClipboard.copySeen(context)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(200))
        paused = true
        AutoClipboard.deliver(context)
        assertTrue(sent.isEmpty())
    }
}
