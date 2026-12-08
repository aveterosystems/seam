// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.clipboard

import android.app.Application
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.os.PersistableBundle
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.session.SessionApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Privacy's "except copies marked as passwords": where that line is. A copy an app marks sensitive stays; what the user shares on purpose goes. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class SensitiveClipTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val sent = ArrayList<String>()
    private val feature = ClipboardFeature(context, object : SessionApi {
        override fun send(payload: Payload) { sent += payload.clipboard.text }
    })

    private fun copy(text: String, sensitive: Boolean) {
        val clip = ClipData.newPlainText("", text)
        if (sensitive) clip.description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
        context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
    }

    @Test fun aCopyMarkedSensitiveIsNeverReadOrSent() {
        copy("hunter2", sensitive = true)
        assertNull(feature.readClip())
        assertFalse(feature.sendCurrent())
        assertTrue(sent.isEmpty())
    }

    @Test fun aPlainCopyGoes() {
        copy("see you at 6", sensitive = false)
        assertTrue(feature.sendCurrent())
        assertEquals(listOf("see you at 6"), sent)
    }

    @Test fun whatTheUserSharesOnPurposeGoesAsItIs() {
        // The share sheet hands over text, not a clip: nothing marks it, and the user chose to send it
        assertTrue(feature.sendNow("hunter2"))
        assertEquals(listOf("hunter2"), sent)
    }

    @Test fun sensitiveCopiesGoOnlyOnceTheUserTurnsThatOn() {
        copy("hunter2", sensitive = true)
        feature.sendSensitive = true
        try {
            assertEquals("hunter2", feature.readClip())
        } finally {
            feature.sendSensitive = false
        }
    }
}
