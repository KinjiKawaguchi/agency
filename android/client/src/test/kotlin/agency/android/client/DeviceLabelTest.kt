package agency.android.client

import agency.android.client.node.*
import agency.android.client.pairing.*
import java.util.UUID
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class DeviceLabelTest {
    @Test fun trimmedLabelsCountUnicodeCodePoints() {
        for (label in listOf("A", "a".repeat(80), "\uD83D\uDCF1".repeat(80), "e\u0301".repeat(40))) {
            assertEquals(label, deviceLabel("  $label  "))
        }
        for (label in listOf("", " \t\n", "a".repeat(81), "\uD83D\uDCF1".repeat(81), "\uD800", "\uDC00")) {
            val failure = assertThrows(NodeFailure::class.java) { deviceLabel(label) }
            assertEquals(Failure.INVALID_DEVICE_LABEL, failure.reason)
            assertEquals("Use 1 to 80 characters for the device label, with no hidden characters.", failure.message)
        }
    }

    @Test fun whitespaceMatchesTheNodesUnicodeSet() {
        val whitespace = "\t\n\u000B\u000C\r \u0085\u00A0\u1680\u2000\u2001\u2002\u2003\u2004" +
            "\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000"
        for (char in whitespace) assertEquals("Android", deviceLabel("${char}Android$char"))
        for (char in '\u001C'..'\u001F') {
            expectFailure(Failure.INVALID_DEVICE_LABEL) { deviceLabel("${char}Android$char") }
        }
    }

    @Test fun sharedHiddenCharactersAreRejectedAndScriptJoinersStay() {
        val shared = wireJson.parseToJsonElement(fixture("../label-hidden-chars")).jsonObject
        for (range in shared.getValue("hidden").jsonArray) {
            val bounds = range.jsonArray.map { it.jsonPrimitive.content.toInt(16) }
            for (code in bounds[0]..bounds[1]) {
                val label = "a${String(Character.toChars(code))}b"
                expectFailure(Failure.INVALID_DEVICE_LABEL) { deviceLabel(label) }
            }
        }
        for (case in shared.getValue("cases").jsonArray) {
            val text = case.jsonObject.getValue("text").jsonPrimitive.content
            val printable = case.jsonObject.getValue("printable").jsonPrimitive.content
            if (text.isNotEmpty() && text == printable) assertEquals(text, deviceLabel(text))
        }
    }

    @Test fun tagCharactersAreRejectedButInTheThreeFlagsOfTheSharedFile() {
        val shared = wireJson.parseToJsonElement(fixture("../label-hidden-chars")).jsonObject
        val flags = shared.getValue("keptSequences").jsonArray.map { flag ->
            flag.jsonArray.joinToString("") { String(Character.toChars(it.jsonPrimitive.content.toInt(16))) }
        }
        assertEquals(3, flags.size)
        val tag = String(Character.toChars(0xE0041))
        for (flag in flags) {
            assertEquals(flag, deviceLabel(flag))
            assertEquals("a${flag}b", deviceLabel("a${flag}b"))
            expectFailure(Failure.INVALID_DEVICE_LABEL) { deviceLabel(flag + tag) }
            expectFailure(Failure.INVALID_DEVICE_LABEL) { deviceLabel(tag + flag) }
            val points = flag.codePoints().toArray()
            for (drop in 1 until points.size) {
                val dropped = points.filterIndexed { at, _ -> at != drop }.joinToString("") { String(Character.toChars(it)) }
                expectFailure(Failure.INVALID_DEVICE_LABEL) { deviceLabel(dropped) }
            }
        }
    }

    @Test fun enrollmentSendsTheTrimmedLabelAndRejectsInvalidInputBeforeAnyRead() {
        val request = decode<DeviceList>(fixture("device-list-p256")).requests.single().copy(custody = "hardware")
        val identity = PairingIdentity(request.publicKey, request.deviceId, request.pairingCode)
        val token = UUID.randomUUID().toString()
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, body ->
            calls.add(path)
            NodeResponse(200, when (path) {
                "/api/about" -> about
                "/api/session" -> """{"writeToken":"$token"}"""
                "/api/devices/requests" -> {
                    assertEquals("Android", wireJson.parseToJsonElement(body!!).jsonObject.getValue("label").jsonPrimitive.content)
                    wireJson.encodeToString(request)
                }
                else -> error("Unexpected fixture path")
            })
        }, release)
        expectFailure(Failure.INVALID_DEVICE_LABEL) { client.requestHardwareDevice("a".repeat(81), identity) }
        assertTrue(calls.isEmpty())
        assertEquals(request, client.requestHardwareDevice("\u0085 Android \u00A0", identity))
        assertEquals(listOf("/api/about", "/api/session", "/api/devices/requests"), calls)
    }
}
