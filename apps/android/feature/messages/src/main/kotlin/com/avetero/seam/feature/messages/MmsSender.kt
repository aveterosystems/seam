// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.PendingIntent
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.telephony.CarrierConfigManager
import android.telephony.SmsManager
import android.util.Log
import java.io.File
import java.util.UUID

/**
 * A picture from the computer sent as an MMS from the phone's number: the PDU Seam writes goes to
 * the cache, Android reads it through [MmsPduProvider], and it's deleted once the sent report
 * comes. MMS has no delivery report here, so a picture stays Sent.
 */
internal class MmsSender(private val app: Context) {
    private val dir = File(app.cacheDir, DIR).apply { mkdirs() }

    init {
        // Left by a run that ended before its report: nothing reads them now
        dir.listFiles()?.forEach { if (System.currentTimeMillis() - it.lastModified() > STALE_MS) it.delete() }
    }

    /**
     * Sends [picture] with [text] to [address], within the carrier's size, re-encoding it smaller
     * if it's over. False when it couldn't go at all.
     */
    fun send(address: String, text: String, picture: ByteArray, mime: String, sent: (String) -> PendingIntent): Boolean {
        val txid = UUID.randomUUID().toString().replace("-", "")
        // An address with no number in it (a sender like BANK) has no PDU: it can't go
        val pdu = runCatching { pdu(txid, address, text, picture, mime) }.getOrNull() ?: return false
        val file = File(dir, "$txid.pdu")
        return runCatching {
            file.writeBytes(pdu)
            val uri = Uri.Builder().scheme("content").authority(authority(app)).path(file.name).build()
            app.getSystemService(SmsManager::class.java).sendMultimediaMessage(app, uri, null, null, sent(file.name))
        }.onFailure {
            file.delete()
            Log.w("SeamMessages", "picture send failed: ${it.javaClass.simpleName}") // the kind only: never the number or text
        }.isSuccess
    }

    private fun pdu(txid: String, address: String, text: String, picture: ByteArray, mime: String): ByteArray? {
        val pdu = MmsPdu.sendReq(txid, address, text, picture, mime)
        val max = carrierMax()
        if (pdu.size <= max) return pdu
        val room = max - (pdu.size - picture.size) - HEADROOM
        val b = Pictures.decode(picture, Pictures.limits.sendSide.toInt()) ?: return null
        val smaller = try { if (room > 0) Pictures.jpeg(b, Pictures.limits.sendSide.toInt(), room) else null } finally { b.recycle() } ?: return null
        return MmsPdu.sendReq(txid, address, text, smaller, "image/jpeg")
    }

    /** The PDU is read: its file goes. */
    fun done(name: String) {
        if (name.matches(Regex("[0-9a-f]{32}\\.pdu"))) File(dir, name).delete()
    }

    private fun carrierMax(): Int = runCatching {
        app.getSystemService(CarrierConfigManager::class.java)
            ?.getConfigForSubId(SmsManager.getDefaultSmsSubscriptionId())
            ?.getInt(CarrierConfigManager.KEY_MMS_MAX_MESSAGE_SIZE_INT)
    }.getOrNull()?.takeIf { it > 0 } ?: DEFAULT_MAX

    companion object {
        const val DIR = "mms"
        /** What most carriers take when they don't say. */
        const val DEFAULT_MAX = 300 * 1024
        /** Room for the headers and parts' own headers. */
        private const val HEADROOM = 2048
        private const val STALE_MS = 60 * 60 * 1000L

        fun authority(context: Context) = "${context.packageName}.mms"
    }
}

/**
 * Serves Seam's MMS PDUs to Android's MMS service, read only, from the cache's mms folder and
 * nowhere else. Not exported: Android reads it through the grant SmsManager makes for the send.
 */
class MmsPduProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor? {
        if (mode != "r") throw SecurityException("read only")
        val name = uri.lastPathSegment ?: return null
        if (!name.matches(Regex("[0-9a-f]{32}\\.pdu"))) return null
        val file = File(File(context!!.cacheDir, MmsSender.DIR), name)
        return if (file.exists()) ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY) else null
    }

    override fun getType(uri: Uri) = "application/vnd.wap.mms-message"
    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, s: String?, a: Array<out String>?) = 0
    override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
}
