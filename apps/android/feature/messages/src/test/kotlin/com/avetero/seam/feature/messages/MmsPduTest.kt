// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import java.io.ByteArrayOutputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class MmsPduTest {
    private fun bytes(vararg b: Int) = ByteArray(b.size) { b[it].toByte() }
    private fun ascii(s: String) = s.toByteArray(Charsets.US_ASCII)

    @Test
    fun a_picture_with_words_is_an_m_send_req_byte_for_byte() {
        val pdu = MmsPdu.sendReq("T1", "+44 7700 900123", "Hi", bytes(0xFF, 0xD8, 0xFF), "image/jpeg")
        val expected = ByteArrayOutputStream().apply {
            write(bytes(0x8C, 0x80)) // message type m-send-req
            write(bytes(0x98)); write(ascii("T1")); write(0) // transaction id
            write(bytes(0x8D, 0x92)) // MMS 1.2
            write(bytes(0x89, 0x01, 0x81)) // From: insert-address token
            write(bytes(0x97)); write(ascii("+447700900123/TYPE=PLMN")); write(0) // To
            write(bytes(0x84, 0xB3)) // multipart/related, last header
            write(bytes(0x02)) // two parts
            // text/plain; charset=utf-8, Content-Location text.txt
            write(bytes(4 + 1 + 9, 2)); write(bytes(0x03, 0x83, 0x81, 0xEA)); write(bytes(0x8E)); write(ascii("text.txt")); write(0); write(ascii("Hi"))
            // image/jpeg, Content-Location image.jpg
            write(bytes(1 + 1 + 10, 3)); write(bytes(0x9E)); write(bytes(0x8E)); write(ascii("image.jpg")); write(0); write(bytes(0xFF, 0xD8, 0xFF))
        }.toByteArray()
        assertArrayEquals(expected, pdu)
    }

    @Test
    fun no_words_is_one_part_and_png_gif_keep_their_types() {
        val png = MmsPdu.sendReq("T", "07700900123", "", bytes(1), "image/png")
        // ...0x84 0xB3, one part, headers 1 + 1 + 10, data 1, image/png
        val tail = png.copyOfRange(png.size - 18, png.size)
        assertArrayEquals(bytes(0x84, 0xB3, 0x01, 12, 1, 0xA0, 0x8E) + ascii("image.png") + bytes(0, 1), tail)
        val gif = MmsPdu.sendReq("T", "07700900123", "", bytes(1), "image/gif")
        assertEquals(0x9D, gif[gif.size - 13].toInt() and 0xFF)
        assertThrows(IllegalArgumentException::class.java) { MmsPdu.sendReq("T", "07700900123", "", bytes(1), "image/heic") }
    }

    @Test
    fun the_address_is_digits_and_a_leading_plus_only() {
        assertEquals("+447700900123", MmsPdu.address(" +44 (7700) 900-123"))
        assertEquals("07700900123", MmsPdu.address("07700 900123"))
        assertThrows(IllegalArgumentException::class.java) { MmsPdu.address("Sam") }
    }

    @Test
    fun uintvar_is_seven_bits_a_byte_most_significant_first() {
        fun enc(v: Long) = ByteArrayOutputStream().also { MmsPdu.uintvar(it, v) }.toByteArray()
        assertArrayEquals(bytes(0x00), enc(0))
        assertArrayEquals(bytes(0x7F), enc(127))
        assertArrayEquals(bytes(0x81, 0x00), enc(128))
        assertArrayEquals(bytes(0x92, 0xA7, 0x60), enc(300_000)) // a whole send-sized picture
        assertArrayEquals(bytes(0x8F, 0xFF, 0xFF, 0xFF, 0x7F), enc(0xFFFFFFFFL))
    }

    @Test
    fun words_keep_utf8_and_a_non_ascii_transaction_id_is_refused() {
        val pdu = MmsPdu.sendReq("T", "1234", "Café", bytes(1), "image/jpeg")
        val word = "Café".toByteArray(Charsets.UTF_8)
        assertEquals(5, word.size)
        assert(pdu.toList().windowed(word.size).any { it == word.toList() })
        assertThrows(IllegalArgumentException::class.java) { MmsPdu.sendReq("é", "1234", "", bytes(1), "image/jpeg") }
    }
}
