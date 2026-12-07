// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatReaderTest {
    @Test fun theAppsOwnConversationIdComesFirst() {
        assertEquals("jo-42", ChatReader.conversation("jo-42", key = "0|com.app|1|null|10", title = "Jo"))
    }

    @Test fun withoutOneTwoPeopleWithOneNameAreNeverOneConversation() {
        val a = ChatReader.conversation(null, key = "0|com.app|1|null|10", title = "Alex")
        val b = ChatReader.conversation(" ", key = "0|com.app|2|null|10", title = "Alex")
        assertNotEquals("each would get the other's replies", a, b)
        assertEquals("the same notification again is the same conversation", a, ChatReader.conversation(null, "0|com.app|1|null|10", "Alex"))
    }

    @Test fun theOwnerIsKnownByTheirKeyNotTheirName() {
        assertTrue(ChatReader.isOwner(sender = "me", senderName = "Alex", me = "me", meName = "Alex"))
        assertFalse("another Alex", ChatReader.isOwner(sender = "alex-2", senderName = "Alex", me = "me", meName = "Alex"))
        assertFalse("another Alex, with no key of their own", ChatReader.isOwner(sender = null, senderName = "Alex", me = "me", meName = "Alex"))
        assertTrue("no keys at all: the name is all there is", ChatReader.isOwner(sender = null, senderName = "Alex", me = null, meName = "Alex"))
        assertFalse(ChatReader.isOwner(sender = null, senderName = "Sam", me = null, meName = "Alex"))
        assertFalse("no owner named", ChatReader.isOwner(sender = null, senderName = "Sam", me = null, meName = null))
    }

    @Test fun aLongTitleOrShortcutStaysWithinTheIdLimitAndApart() {
        val long = "A".repeat(2_000)
        val a = ChatReader.conversation(null, key = "k", title = long + "1")
        val b = ChatReader.conversation(null, key = "k", title = long + "2")
        assertTrue(a.toByteArray().size <= 500)
        assertNotEquals("one start, two conversations", a, b)
        assertEquals("the same one again", a, ChatReader.conversation(null, key = "k", title = long + "1"))
        assertTrue(ChatReader.conversation(long, key = "k", title = "Jo").toByteArray().size <= 500)
        assertTrue("the whole thread id is kept", "app:${"p".repeat(255)}:$a".toByteArray().size <= 1_000)
    }

    @Test fun onlyAConversationTheAppNamesCanBeRepliedTo() {
        assertTrue(ChatReader.repliable("jo-42", hasReplyAction = true))
        assertFalse("no shortcut: two people with one name could share it", ChatReader.repliable(null, hasReplyAction = true))
        assertFalse(ChatReader.repliable(" ", hasReplyAction = true))
        assertFalse(ChatReader.repliable("jo-42", hasReplyAction = false))
    }

    @Test fun someoneWithNoNameIsNeverThePhonesOwner() {
        assertEquals("no sender: the owner", "", ChatReader.senderOf(hasSender = false, sender = null, senderName = "", me = "me", meName = null, title = "Jo"))
        assertEquals("", ChatReader.senderOf(hasSender = true, sender = "me", senderName = "", me = "me", meName = null, title = "Jo"))
        assertEquals("keyed, unnamed, not the owner", "Jo", ChatReader.senderOf(hasSender = true, sender = "x", senderName = "", me = "me", meName = null, title = "Jo"))
        assertEquals("Sam", ChatReader.senderOf(hasSender = true, sender = "x", senderName = "Sam", me = "me", meName = null, title = "Jo"))
    }
}
