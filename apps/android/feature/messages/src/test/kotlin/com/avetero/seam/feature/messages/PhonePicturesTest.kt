// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.net.Uri
import android.os.ParcelFileDescriptor
import com.avetero.seam.crypto.PictureOutcome
import com.avetero.seam.crypto.pictureCantSend
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.PictureMeta
import com.avetero.seam.protocol.v1.PictureRequest
import com.avetero.seam.session.SessionApi
import com.google.protobuf.ByteString
import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.shadows.ShadowLog
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The phone's pictures for the computer, and the MMS it sends for it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
class PhonePicturesTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val out = ArrayList<Payload>()
    private val pictures = PhonePictures(context, object : SessionApi {
        override fun send(payload: Payload) { out += payload }
    }, SmsStore(context.contentResolver))

    private fun ask(id: String, shares: (String) -> Boolean): List<Payload> {
        out.clear()
        pictures.request(PictureRequest.newBuilder().setThreadId("app:com.whatsapp:jo").setMessageId("n:1:a").setPictureId(id).build(), shares)
        return out.toList()
    }

    @Test
    fun a_chats_picture_kept_from_before_isnt_given_once_its_app_is_off() {
        val jpeg = java.io.ByteArrayOutputStream().also {
            android.graphics.Bitmap.createBitmap(40, 30, android.graphics.Bitmap.Config.ARGB_8888).compress(android.graphics.Bitmap.CompressFormat.JPEG, 90, it)
        }.toByteArray()
        pictures.cache.put("n:1:a:p", jpeg, "image/jpeg", "com.whatsapp")
        val on = ask("n:1:a:p") { true }
        assertTrue(on.isNotEmpty() && on.none { it.picturePiece.toByteArray().contentEquals(pictureCantSend("n:1:a:p")) })
        val off = ask("n:1:a:p") { it != "com.whatsapp" }
        assertArrayEquals(pictureCantSend("n:1:a:p"), off.single().picturePiece.toByteArray())
    }

    @Test
    fun clearing_says_which_sends_were_still_arriving_so_they_can_fail() {
        val meta = PictureMeta.newBuilder().setMime("image/jpeg").setWidth(4).setHeight(3).setSize(10)
            .setSha256(ByteString.copyFrom(ByteArray(32))).setCount(1).build()
        assertTrue(pictures.meta("c1", meta.toByteArray(), "+15550100", "hi", 0) is PictureOutcome.Waiting)
        assertEquals(listOf("c1"), pictures.clear())
        assertEquals(emptyList<String>(), pictures.clear())
    }

    @Test
    fun an_address_with_no_number_fails_the_send_instead_of_throwing() {
        var asked = false
        assertFalse(MmsSender(context).send("BANK", "hi", ByteArray(10), "image/jpeg") { asked = true; error("not reached") })
        assertFalse(asked)
    }

    @Test
    fun a_picture_send_that_fails_logs_only_its_kind_deletes_its_pdu_and_says_so() {
        val number = "+447700900123"
        ShadowLog.clear()
        val ok = MmsSender(context).send(number, "On my way", ByteArray(10), "image/jpeg") { name ->
            throw IllegalStateException("$number On my way $name")
        }
        assertFalse(ok)
        assertTrue("the PDU is deleted", File(context.cacheDir, MmsSender.DIR).listFiles().orEmpty().none { it.name.endsWith(".pdu") })
        val logs = ShadowLog.getLogsForTag("SeamMessages")
        assertEquals(listOf("picture send failed: IllegalStateException"), logs.map { it.msg })
        assertTrue("no stack trace", logs.all { it.throwable == null })
        for (secret in listOf("7700", "On my way", ".pdu")) assertTrue(secret, logs.none { secret in it.msg })
    }

    @Test
    fun the_pdu_provider_serves_only_seams_own_pdus_and_only_to_read() {
        val authority = MmsSender.authority(context)
        val p = Robolectric.setupContentProvider(MmsPduProvider::class.java, authority)
        val name = "0123456789abcdef0123456789abcdef.pdu"
        File(File(context.cacheDir, MmsSender.DIR).apply { mkdirs() }, name).writeBytes(byteArrayOf(1, 2, 3))
        File(context.filesDir, "secret.pdu").writeBytes(byteArrayOf(9))
        fun uri(path: String) = Uri.parse("content://$authority/$path")
        for (mode in listOf("w", "rw", "wt")) assertThrows(SecurityException::class.java) { p.openFile(uri(name), mode) }
        assertNull(p.openFile(uri("..%2F..%2Ffiles%2Fsecret.pdu"), "r"))
        assertNull(p.openFile(uri("notes.txt"), "r"))
        assertNull(p.openFile(uri("ffffffffffffffffffffffffffffffff.pdu"), "r")) // none such
        val read = ParcelFileDescriptor.AutoCloseInputStream(p.openFile(uri(name), "r")).use { it.readBytes() }
        assertArrayEquals(byteArrayOf(1, 2, 3), read)
    }
}
