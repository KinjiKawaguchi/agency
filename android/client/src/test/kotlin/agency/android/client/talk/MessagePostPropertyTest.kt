package agency.android.client.talk

import agency.android.client.expectFailure
import agency.android.client.node.*
import kotlin.random.Random
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class MessagePostPropertyTest {
    @Test fun generatedDestinationsKeepTheVerifiedWireBytesAndNeverUseTheTextAsAPath() {
        val random = Random(1857)
        val signed = Json.parseToJsonElement(messageDocument).jsonObject
        repeat(128) {
            val org = id(random)
            val team = id(random)
            val account = id(random)
            val text = List(random.nextInt(1, 30)) { listOf("a", "二", "😀", "\"", "\\", "\n", "\t").random(random) }.joinToString("")
            val body = JsonObject(signed.getValue("body").jsonObject + mapOf(
                "org" to JsonPrimitive(org), "team" to JsonPrimitive(team),
                "account" to JsonPrimitive(account), "text" to JsonPrimitive(text)))
            val document = " \n" + JsonObject(signed + ("body" to body)).toString() + "\t "
            val node = MessageNode(account = account)
            assertEquals(MessageSendResult.Accepted, node.open().send(SignedMessageSubmission(document)))
            val posted = node.calls.single { it.body != null }
            assertEquals("/api/orgs/$org/teams/$team/messages", posted.path)
            assertEquals("{\"message\":$document}", posted.body)
            for (field in listOf("org", "team")) {
                val invalid = JsonObject(body + (field to JsonPrimitive("${body.getValue(field).jsonPrimitive.content}/../outside")))
                expectFailure(Failure.INVALID_INPUT) { SignedMessageSubmission(JsonObject(signed + ("body" to invalid)).toString()) }
            }
        }
    }

    @Test fun malformedSignedWrappersNeverProduceAPostableSubmission() {
        val signed = Json.parseToJsonElement(messageDocument).jsonObject
        SignedMessageSubmission(messageDocument)
        val malformed = listOf(JsonObject(signed - "signer"), JsonObject(signed + ("extra" to JsonPrimitive("private"))),
            JsonObject(signed + ("signature" to JsonPrimitive(""))), JsonObject(signed + ("signer" to JsonPrimitive("../other"))),
            JsonObject(signed + ("body" to JsonNull)))
        for (document in malformed) expectFailure(Failure.INVALID_INPUT) { SignedMessageSubmission(document.toString()) }
    }

    private fun id(random: Random): String = "a" + List(random.nextInt(0, 39)) {
        "abcdefghijklmnopqrstuvwxyz0123456789-".random(random)
    }.joinToString("")
}
