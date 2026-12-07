// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import java.io.ByteArrayOutputStream

/**
 * The smallest M-Send.req (OMA MMS 1.2 encapsulation, WAP-209) that carries one picture and its
 * words, for SmsManager.sendMultimediaMessage: Android sends the PDU as given, so Seam writes it.
 * From is the insert-address token, so the carrier puts the phone's own number in.
 */
object MmsPdu {
    /** One recipient, optional words, and a picture whose mime is image/jpeg, png or gif. */
    fun sendReq(transactionId: String, to: String, text: String, picture: ByteArray, mime: String): ByteArray {
        require(transactionId.all { it.code in 0x20..0x7E }) { "transaction id is ASCII" }
        val out = ByteArrayOutputStream()
        out.write(0x8C); out.write(0x80) // X-Mms-Message-Type: m-send-req
        out.write(0x98); textString(out, transactionId) // X-Mms-Transaction-Id
        out.write(0x8D); out.write(0x92) // X-Mms-MMS-Version: 1.2
        out.write(0x89); out.write(0x01); out.write(0x81) // From: insert-address token
        out.write(0x97); textString(out, "${address(to)}/TYPE=PLMN") // To
        out.write(0x84); out.write(0xB3) // Content-Type (last header): application/vnd.wap.multipart.related
        val parts = buildList {
            if (text.isNotEmpty()) add(Part(byteArrayOf(0x03, 0x83.toByte(), 0x81.toByte(), 0xEA.toByte()), "text.txt", text.toByteArray(Charsets.UTF_8)))
            add(Part(byteArrayOf(imageType(mime).toByte()), "image" + extension(mime), picture))
        }
        uintvar(out, parts.size.toLong())
        for (p in parts) {
            val headers = ByteArrayOutputStream().apply {
                write(p.contentType)
                write(0x8E); textString(this, p.location) // Content-Location
            }.toByteArray()
            uintvar(out, headers.size.toLong())
            uintvar(out, p.data.size.toLong())
            out.write(headers)
            out.write(p.data)
        }
        return out.toByteArray()
    }

    private class Part(val contentType: ByteArray, val location: String, val data: ByteArray)

    /** WAP well-known content types, as short integers. */
    private fun imageType(mime: String) = when (mime) {
        "image/jpeg" -> 0x9E
        "image/gif" -> 0x9D
        "image/png" -> 0xA0
        else -> throw IllegalArgumentException("not a picture MMS carries")
    }

    private fun extension(mime: String) = when (mime) {
        "image/gif" -> ".gif"
        "image/png" -> ".png"
        else -> ".jpg"
    }

    /** A number as the carrier takes it: digits and a leading +, nothing else. */
    fun address(number: String): String {
        val digits = number.filter(Char::isDigit)
        require(digits.isNotEmpty()) { "no number" }
        return if (number.trimStart().startsWith("+")) "+$digits" else digits
    }

    /** Text-string: a quote first when it starts above 0x7F, then NUL-terminated. */
    private fun textString(out: ByteArrayOutputStream, s: String) {
        val b = s.toByteArray(Charsets.UTF_8)
        if (b.isNotEmpty() && (b[0].toInt() and 0xFF) > 0x7F) out.write(0x7F)
        out.write(b)
        out.write(0)
    }

    /** Variable-length unsigned integer: 7 bits a byte, most significant first, high bit = more. */
    fun uintvar(out: ByteArrayOutputStream, value: Long) {
        require(value in 0..0xFFFFFFFFL)
        val groups = ArrayList<Int>()
        var v = value
        do {
            groups += (v and 0x7F).toInt()
            v = v shr 7
        } while (v > 0)
        for (i in groups.indices.reversed()) out.write(groups[i] or if (i > 0) 0x80 else 0)
    }
}
