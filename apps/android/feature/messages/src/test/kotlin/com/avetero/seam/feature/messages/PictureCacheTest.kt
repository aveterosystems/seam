// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import java.io.ByteArrayInputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class PictureCacheTest {
    @Test
    fun it_keeps_at_most_its_bytes_dropping_the_least_recently_used() {
        val c = PictureCache(maxBytes = 100)
        c.put("a", ByteArray(40), "image/jpeg")
        c.put("b", ByteArray(40), "image/jpeg")
        c.get("a") // used: b is now the oldest
        c.put("c", ByteArray(40), "image/jpeg")
        assertNotNull(c.get("a"))
        assertNull(c.get("b"))
        assertNotNull(c.get("c"))
        assertEquals(80, c.bytes)
    }

    @Test
    fun one_bigger_than_it_all_isnt_kept_and_putting_again_replaces() {
        val c = PictureCache(maxBytes = 100)
        c.put("big", ByteArray(101), "image/jpeg")
        assertNull(c.get("big"))
        c.put("a", ByteArray(10), "image/jpeg")
        c.put("a", ByteArray(30), "image/png")
        assertEquals(30, c.bytes)
        assertEquals("image/png", c.get("a")!!.second)
        c.clear()
        assertEquals(0, c.bytes)
        assertNull(c.get("a"))
    }

    @Test
    fun a_chats_picture_isnt_given_once_its_app_isnt_shared() {
        val c = PictureCache(maxBytes = 100)
        c.put("n:1:a", ByteArray(10), "image/jpeg", app = "com.whatsapp")
        c.put("mp7", ByteArray(10), "image/jpeg") // an MMS: no app
        assertNotNull(c.get("n:1:a") { it == "com.whatsapp" })
        assertNull(c.get("n:1:a") { false })
        assertNotNull(c.get("mp7") { false })
        assertNotNull("still kept, for when it's On again", c.get("n:1:a"))
    }

    @Test
    fun read_bounded_stops_past_its_limit() {
        assertArrayEquals(ByteArray(100) { 1 }, readBounded(ByteArrayInputStream(ByteArray(100) { 1 }), 100))
        assertNull(readBounded(ByteArrayInputStream(ByteArray(101)), 100))
    }
}
