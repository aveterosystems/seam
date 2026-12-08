// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Application
import android.app.Notification
import android.app.Person
import android.os.Process
import android.service.notification.StatusBarNotification
import com.avetero.seam.feature.notifications.AppEntry
import com.avetero.seam.feature.notifications.AppMode
import com.avetero.seam.feature.notifications.NotificationPrefs
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.protocol.v1.ReplyKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Messages decides which chats it takes by its own switches, not Computer notifications'. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class ChatAppsTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val jo = Person.Builder().setName("Jo Lee").setUri("tel:+44 7700 900123").build()

    private fun notification(app: String, secret: Boolean = false): StatusBarNotification {
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build())
            .addMessage(Notification.MessagingStyle.Message("Lunch Sunday?", 1_000, jo))
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style)
            .setVisibility(if (secret) Notification.VISIBILITY_SECRET else Notification.VISIBILITY_PRIVATE).build()
        @Suppress("DEPRECATION")
        return StatusBarNotification(app, app, 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    private fun takes(sbn: StatusBarNotification, asked: Boolean = true, paused: Boolean = false, apps: ChatApps = ChatApps()) =
        NotificationsFeature.isConversation(sbn.notification) && ChatApps.takes(sbn, own = "com.avetero.seam", asked = asked, paused = paused, apps = apps)

    @Test fun aChatFromAnAppOffForComputerNotificationsIsStillTaken() {
        // Computer notifications: off altogether, this app Off, Quiet while unlocked on. None of it is an input
        val banners = NotificationPrefs(enabled = false, quietWhileUsingPhone = true, apps = listOf(AppEntry("com.google.android.apps.messaging", "Messages", AppMode.Off)))
        assertEquals(AppMode.Off, banners.mode("com.google.android.apps.messaging"))
        assertTrue("every app starts on in Messages, RCS included", takes(notification("com.google.android.apps.messaging")))
        assertTrue(takes(notification("com.whatsapp")))
    }

    @Test fun anAppSwitchedOffInMessagesIsNotTaken() {
        val apps = ChatApps().switched("com.whatsapp", on = false)
        assertFalse(takes(notification("com.whatsapp"), apps = apps))
        assertTrue("others stay on", takes(notification("org.thoughtcrime.securesms"), apps = apps))
        assertTrue("on again", takes(notification("com.whatsapp"), apps = apps.switched("com.whatsapp", on = true)))
    }

    @Test fun pausedSecretSeamsOwnAndNotSetUpAreNeverTaken() {
        assertFalse("paused", takes(notification("com.whatsapp"), paused = true))
        assertFalse("marked secret for the lock screen", takes(notification("com.whatsapp", secret = true)))
        assertFalse("Seam's own", takes(notification("com.avetero.seam")))
        assertFalse("the computer hasn't asked for conversations", takes(notification("com.whatsapp"), asked = false))
    }

    @Test fun onlyConversationsAreHandedToMessages() {
        val plain = Notification.Builder(context, "x").setSmallIcon(android.R.drawable.ic_dialog_info).setContentText("Your order shipped").build()
        assertFalse(NotificationsFeature.isConversation(plain))
        assertTrue(NotificationsFeature.isConversation(notification("com.whatsapp").notification))
    }

    @Test fun switchingAnAppOffDropsItsChatsAndPictures() {
        val log = ChatLog()
        val wa = log.add(ChatEvent("com.whatsapp", "WhatsApp", "jo", "Jo", false, "k1", true, listOf(ChatMessage("Jo", "Hi", 1_000)))).single()
        val signal = log.add(ChatEvent("org.signal", "Signal", "sam", "Sam", false, "k2", true, listOf(ChatMessage("Sam", "Yo", 1_000)))).single()
        val cache = PictureCache()
        cache.put("p1", ByteArray(10), "image/jpeg", "com.whatsapp")
        cache.put("p2", ByteArray(20), "image/jpeg", "org.signal")
        assertEquals("its conversations, for removed_threads", listOf(wa), log.drop("com.whatsapp"))
        cache.drop("com.whatsapp")
        assertFalse(log.has(wa))
        assertTrue(log.has(signal))
        assertNull(cache.get("p1"))
        assertEquals(20, cache.bytes)
    }

    @Test fun switchingAnAppOffTellsTheComputerToDropItsChats() {
        val log = ChatLog()
        val wa = log.add(ChatEvent("com.whatsapp", "WhatsApp", "jo", "Jo", false, "k1", true, listOf(ChatMessage("Jo", "Hi", 1_000)))).single()
        val held = Held()
        held.removed(log.drop("com.whatsapp"))
        var sync: com.avetero.seam.protocol.v1.MessageSync? = null
        held.flush(paused = false, log::has, { log.thread(it, 0) }) { sync = it }
        assertEquals(listOf(wa), sync!!.removedThreadsList)
    }

    @Test fun aReplyGoesAsATextOnlyFromTheDefaultAppOnAndAllowedToText() {
        val sms = "com.google.android.apps.messaging"
        fun may(app: String = sms, on: Boolean = true, canSendSms: Boolean = true) =
            ChatApps.mayText(app, "+447700900123", group = false, defaultSms = sms, on = on, canSendSms = canSendSms) { true }
        assertTrue(may())
        assertFalse("not the default texting app", may(app = "com.whatsapp"))
        assertFalse("switched off in Messages", may(on = false))
        assertFalse("no permission to send texts", may(canSendSms = false))
        assertFalse("the default changed since", ChatApps.mayText(sms, "+447700900123", false, "com.other.sms", true, true) { true })
    }

    @Test fun switchesSurviveSavingAndStartOn() {
        val a = ChatApps().seen("com.whatsapp", "WhatsApp").seen("org.signal", "Signal").switched("org.signal", on = false)
        assertEquals(a, ChatApps.fromJson(a.toJson()))
        assertEquals(listOf("Signal", "WhatsApp"), a.seen.map { it.name })
        assertTrue(ChatApps().on("anything"))
        assertEquals(ChatApps(), ChatApps.fromJson("{"))
    }

    @Test fun theDefaultSmsAppsChatNamesTheNumberForATextReply() {
        val e = ChatReader.read(notification("com.google.android.apps.messaging"), "Messages", canReply = false)!!
        assertEquals("+447700900123", e.number)
        val log = ChatLog()
        val id = log.add(e).single()
        assertEquals("no notification, can't text", ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0)!!.reply)
        assertEquals("no notification, can text", ReplyKind.REPLY_KIND_SMS, log.thread(id, 0, textsFrom = "com.google.android.apps.messaging")!!.reply)
        assertEquals("the texting app changed since: no text reply", ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0, textsFrom = "com.other.sms")!!.reply)
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, log.threads({ 0 }, textsFrom = "com.other.sms").single().reply)
        assertEquals("com.google.android.apps.messaging", Threads.chatApp(id))
    }

    /** A UK phone's reading: national numbers of ten or more digits, nothing shorter. */
    private val e164 = { n: String -> n.filter(Char::isDigit).let { d -> if (d.startsWith("0") && d.length >= 10) "+44" + d.drop(1) else if (n.startsWith("+")) "+$d" else null } }

    @Test fun aNumberIsReadOnlyWhenItIsOneAndUnambiguous() {
        assertEquals("+15551234567", ChatReader.numberOf(listOf("tel:+1 (555) 123-4567"), listOf(null), e164))
        assertEquals("a key that's a full number", "+447700900123", ChatReader.numberOf(listOf(null), listOf("07700 900123"), e164))
        assertEquals("a tel: link wins over a key", "+447700900456", ChatReader.numberOf(listOf("tel:07700 900456"), listOf("07700900123"), e164))
        assertEquals("a contact lookup key isn't a number", "", ChatReader.numberOf(listOf(null), listOf("0r1-2C3E4A"), e164))
        assertEquals("two numbers: never guess", "", ChatReader.numberOf(listOf("tel:+447700900123", "tel:+447700900456"), emptyList(), e164))
        assertEquals("", ChatReader.numberOf(listOf("mailto:jo@example.com"), listOf(null), e164))
    }

    @Test fun aKeyThatIsAShortOrPremiumNumberIsNeverTexted() {
        assertEquals("a short code", "", ChatReader.numberOf(listOf(null), listOf("87654"), e164))
        assertEquals("digits a key happens to hold", "", ChatReader.numberOf(listOf(null), listOf("123"), e164))
        assertEquals("no country known: no number from a key", "", ChatReader.numberOf(listOf(null), listOf("07700 900123")) { null })
        assertEquals("too short to be international", "", ChatReader.numberOf(listOf(null), listOf("+12345")) { "+12345" })
        assertEquals("nor a short tel: link", "", ChatReader.numberOf(listOf("tel:123456"), emptyList(), e164))
        assertEquals("a short tel: link doesn't hide a key that's a full number", "+447700900123", ChatReader.numberOf(listOf("tel:87654"), listOf("07700900123"), e164))
        assertEquals("a tel: link in full needs no country", "+447700900123", ChatReader.numberOf(listOf("tel:+44 7700 900123"), emptyList()) { null })
    }

    @Test fun onlyAOneToOneDefaultAppChatWithAnSmsConversationIsTextable() {
        val sms = "com.google.android.apps.messaging"
        val known = { n: String -> n == "+447700900123" }
        assertTrue(ChatApps.textable(sms, "+447700900123", group = false, defaultSms = sms, hasSmsThread = known))
        assertFalse("no SMS conversation with them yet", ChatApps.textable(sms, "+447700900999", group = false, defaultSms = sms, hasSmsThread = known))
        assertFalse("a group", ChatApps.textable(sms, "+447700900123", group = true, defaultSms = sms, hasSmsThread = known))
        assertFalse("another app's chat: its number is blanked", ChatApps.textable("com.whatsapp", "+447700900123", group = false, defaultSms = sms, hasSmsThread = known))
        assertFalse("no number", ChatApps.textable(sms, "", group = false, defaultSms = sms) { true })
    }

    @Test fun aChatWithATitleOrTwoOtherPeopleIsAGroupAndNeverTexted() {
        val sam = Person.Builder().setName("Sam").setUri("tel:+44 7700 900456").build()
        fun read(style: Notification.MessagingStyle): ChatEvent {
            val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style).build()
            @Suppress("DEPRECATION")
            val sbn = StatusBarNotification("com.google.android.apps.messaging", "x", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
            return ChatReader.read(sbn, "Messages", canReply = true)!!
        }
        val me = Person.Builder().setName("Me").build()
        val titled = read(Notification.MessagingStyle(me).setConversationTitle("Family").setGroupConversation(false)
            .addMessage(Notification.MessagingStyle.Message("Lunch Sunday?", 1_000, jo)))
        assertTrue("a conversation title", titled.group)
        assertEquals("", titled.number)
        val two = read(Notification.MessagingStyle(me).addMessage(Notification.MessagingStyle.Message("Lunch Sunday?", 1_000, jo))
            .addMessage(Notification.MessagingStyle.Message("I'm in", 2_000, sam)))
        assertTrue("two other people wrote", two.group)
        assertEquals("", two.number)
    }

    @Test fun aChatIsAGroupOnceItsKeptHistoryHasTwoOtherPeople() {
        val sms = "com.google.android.apps.messaging"
        fun from(who: String, at: Long) = ChatEvent(sms, "Messages", "c1", "Jo", group = false, key = "k", canReply = false,
            messages = listOf(ChatMessage(who, "Hi", at)), number = "+447700900123")
        val log = ChatLog()
        val id = log.add(from("Jo", 1_000)).single()
        assertEquals("+447700900123", log.textTarget(id))
        log.add(from("Sam", 2_000))
        assertNull("one notification each, two people in all: a group", log.textTarget(id))
        assertTrue(log.thread(id, 0)!!.group)
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0, textsFrom = sms)!!.reply)
        log.add(from("Jo", 3_000))
        assertNull("still a group, though this notification shows one person", log.textTarget(id))
        assertFalse(ChatReader.isGroup(false, " ", listOf("Jo", "", "Jo")))
        assertTrue(ChatReader.isGroup(true, null, emptyList()))
    }

    /** The default texting app's notification, with no shortcut, on one reused key, of [messages]. */
    private fun sms(vararg messages: Notification.MessagingStyle.Message): StatusBarNotification {
        val style = Notification.MessagingStyle(Person.Builder().setName("Me").build()).apply { messages.forEach(::addMessage) }
        val n = Notification.Builder(context, "chats").setSmallIcon(android.R.drawable.ic_dialog_info).setStyle(style).build()
        @Suppress("DEPRECATION")
        return StatusBarNotification("com.google.android.apps.messaging", "x", 7, null, Process.myUid(), 0, 0, n, Process.myUserHandle(), 1_000)
    }

    private fun readSms(vararg messages: Notification.MessagingStyle.Message) = ChatReader.read(sms(*messages), "Messages", canReply = false, e164)!!

    @Test fun twoPeopleWithOneNameInOneNotificationAreAGroup() {
        val alex = Person.Builder().setName("Alex").setUri("tel:+44 7700 900123").build()
        val otherAlex = Person.Builder().setName("Alex").setKey("lookup-2").build()
        val e = readSms(Notification.MessagingStyle.Message("Hi", 1_000, alex), Notification.MessagingStyle.Message("Hey", 2_000, otherAlex))
        assertTrue(e.group)
        assertEquals("never texted to one of them", "", e.number)
    }

    @Test fun aRenamedContactIsStillOnePerson() {
        fun jo(name: String) = Person.Builder().setName(name).setKey("lookup-1").setUri("tel:+44 7700 900123").build()
        val log = ChatLog()
        val id = log.add(readSms(Notification.MessagingStyle.Message("Hi", 1_000, jo("Jo")))).single()
        log.add(readSms(Notification.MessagingStyle.Message("Hi", 1_000, jo("Jo")), Notification.MessagingStyle.Message("Still on?", 2_000, jo("Joseph"))))
        assertFalse(log.thread(id, 0)!!.group)
        assertEquals("+447700900123", log.textTarget(id))
    }

    @Test fun twoContactsWithOneNameOnOneReusedNotificationAreNeverTextedEitherNumber() {
        fun alex(number: String) = Person.Builder().setName("Alex").setUri("tel:$number").build()
        val log = ChatLog()
        val id = log.add(readSms(Notification.MessagingStyle.Message("Hi", 1_000, alex("+447700900123")))).single()
        assertEquals("+447700900123", log.textTarget(id))
        // The app reuses its notification (same key, same title, no shortcut) for the other Alex
        assertEquals(id, log.add(readSms(Notification.MessagingStyle.Message("Hello", 2_000, alex("+447700900456")))).single())
        assertNull(log.textTarget(id))
        log.add(readSms(Notification.MessagingStyle.Message("Again", 3_000, alex("+447700900123"))))
        assertNull("not the first one's either, for good", log.textTarget(id))
    }

    @Test fun twoNumbersForOneConversationAreNeverTexted() {
        val sms = "com.google.android.apps.messaging"
        fun named(number: String, at: Long) = ChatEvent(sms, "Messages", "Alex/k", "Alex", group = false, key = "k", canReply = false,
            messages = listOf(ChatMessage("Alex", "Hi", at)), number = number)
        val log = ChatLog()
        val id = log.add(named("+447700900123", 1_000)).single()
        log.add(named("+447700900456", 2_000))
        assertNull(log.textTarget(id))
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0, textsFrom = sms)!!.reply)
    }

    @Test fun aNumberLearnedLaterChangesHowItCanBeRepliedToWithoutAConnection() {
        val sms = "com.google.android.apps.messaging"
        fun event(number: String) = ChatEvent(sms, "Messages", "jo", "Jo", group = false, key = "k", canReply = false,
            messages = listOf(ChatMessage("Jo", "Hi", 1_000)), number = number)
        val log = ChatLog()
        val id = log.add(event("")).single()
        val held = ArrayList<String>()
        assertEquals("not worth a connection of its own", emptyList<String>(), log.add(event("+447700900123"), quiet = { held += it }))
        assertEquals("but the computer hears with the next sync", listOf(id), held)
        assertEquals(ReplyKind.REPLY_KIND_SMS, log.thread(id, 0, textsFrom = sms)!!.reply)
        log.add(event("+447700900123"), quiet = { held += it })
        assertEquals("the same again is no change", 1, held.size)
    }

    @Test fun theFirstLoadStartsAppsSetToSenderOnlyOffAndEveryOtherOn() {
        val old = NotificationPrefs(apps = listOf(
            AppEntry("com.whatsapp", "WhatsApp", AppMode.TitleOnly),
            AppEntry("org.signal", "Signal", AppMode.Off),
            AppEntry("com.slack", "Slack", AppMode.On),
        ))
        val apps = ChatApps.initial(null) { old }
        assertFalse("Sender only: kept off the computer", apps.on("com.whatsapp"))
        assertTrue("Off only meant no banners", apps.on("org.signal"))
        assertTrue(apps.on("com.slack"))
        assertTrue("an app never listed", apps.on("com.other"))
    }

    @Test fun savedSwitchesAreNeverOverwrittenByComputerNotifications() {
        val saved = ChatApps().switched("org.signal", on = false).toJson()
        val apps = ChatApps.initial(saved) { error("Computer notifications' modes are read on the first load only") }
        assertTrue(apps.on("com.whatsapp"))
        assertFalse(apps.on("org.signal"))
    }

    @Test fun detectedMessagingAppsAreListedBeforeAnyChatComesFromThem() {
        val sms = ChatApp("com.google.android.apps.messaging", "Messages")
        val apps = ChatApps().seen("org.telegram.messenger", "Telegram")
        val detected = listOf(ChatApp("com.whatsapp", "WhatsApp"), ChatApp("org.thoughtcrime.securesms", "Signal"), ChatApp("org.telegram.messenger", "Telegram"))
        assertEquals(
            "each once, by name",
            listOf("Messages", "Signal", "Telegram", "WhatsApp"),
            apps.listed(sms, detected).map { it.name },
        )
        assertTrue("listed apps start on", apps.listed(sms, detected).all { apps.on(it.id) })
    }

    @Test fun anAppAddedByHandIsListedOnAndReadInFull() {
        val apps = ChatApps().switched("com.bank", on = false).add(ChatApp("com.bank", "Bank"))
        assertEquals(listOf("Bank"), apps.listed(null).map { it.name })
        assertTrue("added means on", apps.on("com.bank"))
        assertTrue(apps.byHand("com.bank"))
        assertFalse("found or seen, only its conversations are read", apps.seen("com.whatsapp", "WhatsApp").byHand("com.whatsapp"))
    }

    @Test fun aRemovedAppIsNotListedAndItsChatsAreNotTaken() {
        val apps = ChatApps().seen("com.whatsapp", "WhatsApp").add(ChatApp("com.bank", "Bank")).remove("com.whatsapp").remove("com.bank")
        val detected = listOf(ChatApp("com.whatsapp", "WhatsApp"))
        assertEquals("found again, still gone", emptyList<ChatApp>(), apps.listed(null, detected))
        assertFalse("as switched off", apps.on("com.whatsapp"))
        assertFalse(takes(notification("com.whatsapp"), apps = apps))
        assertFalse(apps.byHand("com.bank"))
        assertFalse("a chat since doesn't bring it back", apps.seen("com.whatsapp", "WhatsApp").listed(null).any { it.id == "com.whatsapp" })
        val back = apps.add(ChatApp("com.whatsapp", "WhatsApp"))
        assertTrue("added again, it's back and on", back.on("com.whatsapp") && back.listed(null).any { it.id == "com.whatsapp" })
    }

    @Test fun theTextingAppIsNeverLeftOut() {
        val sms = ChatApp("com.google.android.apps.messaging", "Messages")
        assertEquals(listOf("Messages"), ChatApps().remove(sms.id).listed(sms).map { it.name })
    }

    @Test fun additionsAndRemovalsSurviveSaving() {
        val apps = ChatApps().seen("com.whatsapp", "WhatsApp").switched("org.signal", on = false).add(ChatApp("com.bank", "Bank")).remove("com.slack")
        assertEquals(apps, ChatApps.fromJson(apps.toJson()))
    }

    @Test fun switchesSavedBeforeAddingAndRemovingStillLoad() {
        val old = """{"seen":[{"id":"com.whatsapp","name":"WhatsApp"}],"off":["org.signal"]}"""
        assertEquals(ChatApps(listOf(ChatApp("com.whatsapp", "WhatsApp")), setOf("org.signal")), ChatApps.fromJson(old))
    }

    private fun carApp(xml: String) = android.util.Xml.newPullParser().apply { setInput(java.io.StringReader(xml)) }

    @Test fun anAndroidAutoAppThatReadsOutNotificationsIsAMessagingApp() {
        assertTrue(ChatAppFinder.usesNotifications(carApp("""<automotiveApp><uses name="media"/><uses name="notification"/></automotiveApp>""")))
        assertFalse("media only", ChatAppFinder.usesNotifications(carApp("""<automotiveApp><uses name="media"/></automotiveApp>""")))
        assertFalse(ChatAppFinder.usesNotifications(carApp("""<automotiveApp/>""")))
        assertTrue("Messages, as it ships", ChatAppFinder.usesNotifications(carApp("""<automotiveApp><uses name="notification"/><uses name="template"/><uses name="sms"/></automotiveApp>""")))
        assertFalse("Maps, as it ships", ChatAppFinder.usesNotifications(carApp("""<automotiveApp><uses name="projection"/><uses name="notification"/></automotiveApp>""")))
        assertFalse("another tag", ChatAppFinder.usesNotifications(carApp("""<automotiveApp><notification name="notification"/></automotiveApp>""")))
    }

    @Test fun theLastChatIsATimePerAppKeptToTheMinuteAndSaved() {
        val apps = ChatApps().chatted("com.whatsapp", 1_000_000)
        assertEquals("rounded down to its minute: no seconds are kept", mapOf("com.whatsapp" to 960_000L), apps.last)
        assertSame("the same minute's last millisecond changes nothing, so nothing is saved", apps, apps.chatted("com.whatsapp", 1_019_999))
        assertEquals("the next minute's first", 1_020_000L, apps.chatted("com.whatsapp", 1_020_000).last["com.whatsapp"])
        assertEquals(1_080_000L, apps.chatted("com.whatsapp", 1_099_999).last["com.whatsapp"])
        assertEquals(apps, ChatApps.fromJson(apps.toJson()))
        assertTrue("switches saved before last chats were kept still load", ChatApps.fromJson("""{"seen":[],"off":[]}""").last.isEmpty())
    }
}
