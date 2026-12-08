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
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowClipboardManager
import java.time.Duration

/** Pausing captures nothing: a copy noticed while paused (full build, accessibility on) is never read from the clipboard. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class, shadows = [PausedClipboardTest.CountingClipboard::class])
class PausedClipboardTest {
    /** Robolectric's clipboard, counting each read of what's on it. */
    @Implements(ClipboardManager::class)
    class CountingClipboard : ShadowClipboardManager() {
        @Implementation
        override fun getPrimaryClip(): ClipData? {
            reads++
            return super.getPrimaryClip()
        }

        companion object {
            @Volatile var reads = 0
        }
    }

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
        CountingClipboard.reads = 0 // only Seam's reads count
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
        assertTrue("the fixture sees a read", CountingClipboard.reads > 0)
        assertEquals(listOf("see you at 6"), sent)
    }

    @Test fun pausedACopyIsNeverRead() {
        paused = true
        copyNoticed("see you at 6")
        assertEquals("the clipboard is never read", 0, CountingClipboard.reads)
        assertTrue(sent.isEmpty())
    }

    /** Resumed, copies are read again. */
    @Test fun afterTheResumeACopyIsReadAgain() {
        paused = true
        copyNoticed("during")
        paused = false
        AutoClipboard.stop(context)
        copyNoticed("after")
        assertTrue(CountingClipboard.reads > 0)
        assertEquals(listOf("after"), sent)
    }

    @Test fun pausedAfterTheCopyWasNoticedItIsStillNotRead() {
        copy("see you at 6")
        AutoClipboard.start(context, feature)
        AutoClipboard.copySeen(context)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(200))
        paused = true
        AutoClipboard.deliver(context)
        assertEquals("the clipboard is never read", 0, CountingClipboard.reads)
        assertTrue(sent.isEmpty())
    }
}
