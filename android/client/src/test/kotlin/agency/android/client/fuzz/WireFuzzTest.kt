package agency.android.client.fuzz

import agency.android.client.node.NodeFailure
import agency.android.client.signin.SignInFailure
import agency.android.client.talk.ConversationHttpFailure
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Any bytes from the node are read into a value or refused with an error the client names, never an uncaught exception (agency#2308, item 3).
 *
 * Every way the client reads a node's answer ([surfaces]: the real call of the client, over a transport that answers with fixtures except where
 * the bytes under test are) is fed what the node could send and what it should not: the fixtures with fields dropped, values of the wrong type, huge
 * numbers, text that is not JSON, deep nesting, long strings, lone surrogate escapes and bytes that are not UTF-8, values of other fixtures put in, and
 * JSON made at random from the names the fixtures use; and every value of every fixture at its edges. The caught errors are [NodeFailure],
 * [SignInFailure] and [ConversationHttpFailure]; any other exception (a number that overflows, a `NumberFormatException`, an index out of range, a
 * `NullPointerException`, a `StackOverflowError`) would end the app, so it is the failure, and the report names the case.
 *
 * The inputs come from a seeded generator, so a failure is made again (environment variables, or `-D` properties of the test task):
 *
 *     AGENCY_FUZZ_SEED=<hex>     the run's seed (the default is fixed, so CI runs the same inputs each time)
 *     AGENCY_FUZZ_CASES=<n>      random cases for each surface (default 400)
 *     AGENCY_FUZZ_TYPE=<name>    only this surface, with AGENCY_FUZZ_CASE=<n> only this random case; an edge case is named `edge <n>` in the report
 */
class WireFuzzTest {
    private val seed = (System.getenv("AGENCY_FUZZ_SEED")?.toLongOrNull(16)) ?: 0xA6E7C0DE2308L
    private val cases = System.getenv("AGENCY_FUZZ_CASES")?.toIntOrNull() ?: 400
    private val only = System.getenv("AGENCY_FUZZ_TYPE")
    private val onlyCase = System.getenv("AGENCY_FUZZ_CASE")?.toIntOrNull()
    private val chosen get() = surfaces.filter { only == null || only == it.name }

    private val statuses = listOf(201, 204, 299, 300, 301, 304, 400, 401, 403, 404, 409, 422, 429, 500, 503, 0, 99, 600)

    private class Violation(val key: String, val description: String)

    private fun isCaught(failure: Throwable): Boolean = failure is NodeFailure || failure is SignInFailure || failure is ConversationHttpFailure

    /** What came of the bytes: `null` for a value, the caught error, or a violation. */
    private fun attempt(surface: Surface, label: String, bytes: ByteArray, status: Int): Pair<Throwable?, Violation?> {
        val started = System.nanoTime()
        val failure = try {
            surface.run(String(bytes, Charsets.UTF_8), status)
            null
        } catch (failure: Throwable) {
            failure
        }
        val seconds = (System.nanoTime() - started) / 1e9
        if (failure == null || isCaught(failure)) {
            return failure to if (seconds > 10) Violation("slow ${surface.name}", "${surface.name} $label took ${"%.1f".format(seconds)} s") else null
        }
        val frames = failure.stackTrace.filter { it.className.startsWith("agency.") && !it.className.startsWith("agency.android.client.fuzz") || it.className.startsWith("kotlinx.") }
        val where = frames.firstOrNull()?.let { "${it.className}.${it.methodName}:${it.lineNumber}" } ?: "?"
        val preview = String(bytes.copyOf(minOf(bytes.size, 300)), Charsets.UTF_8).replace("\n", "\\n")
        return failure to Violation(
            "${failure::class.simpleName} at $where",
            "${surface.name} $label (seed ${seed.toString(16)}, status $status, ${bytes.size} bytes): ${failure::class.qualifiedName}: ${failure.message?.take(200)}\n" +
                frames.take(6).joinToString("\n") { "      at $it" } + "\n      input: $preview",
        )
    }

    private fun report(violations: List<Violation>): String =
        violations.groupBy { it.key }.entries.joinToString("\n\n") { (key, same) -> "$key (${same.size} cases)\n    ${same.first().description}" }

    /** A type the client decodes with no surface here is a type nobody feeds bad bytes: the list below changes only with `WireSurfaces.kt`. */
    @Test fun everyTypeTheClientDecodesHasASurface() {
        val sources = File(System.getProperty("agency.fixtures"), "../../android/client/src/main/kotlin")
        val decoded = sources.walkTopDown().filter { it.extension == "kt" }
            .flatMap { file ->
                // `decode<Type>(...)` and a type the compiler infers: `fun devices(): DeviceList = decode(...)`.
                listOf(Regex("""decode(?:FromString)?<(\w+)>"""), Regex("""\): (\w+) = decode\(""")).flatMap { it.findAll(file.readText()).map { match -> match.groupValues[1] } }
            }.toSet() - "T"
        val covered = setOf("About", "TeamSnapshot", "DeviceList", "DeviceRequest", "Session", "ErrorBody", "JsonObject", "MeWire", "ConversationList", "Conversation", "ReadMarked", "DecisionLogWire")
        assertEquals("Add the type to WireSurfaces.kt and to this list", covered, decoded)
        assertTrue(surfaces.map { it.name }.containsAll(listOf("About", "Me", "TeamSnapshot", "DeviceList", "DeviceRequest", "Session", "ErrorBody", "ConversationList", "Conversation", "ReadMarked", "DecisionLog")))
    }

    /**
     * An answer read with `parseToJsonElement`, or with any other call of a JSON parser, is no `decode<T>`, and the guard above does not find it. So this one does not look for spellings of a
     * call; it looks at who may reach a parser at all. No other JSON library is in the client. The `Json` object and `wireJson` are named in a few files only, as many times as each is
     * named here, so that a new use, in whatever spelling, fails until the file's answers have a surface; and each `parseToJsonElement` call of those files is named with the surface that
     * feeds its answer bad bytes, or `input` for a text the app made itself. The tokens are counted on the raw text, comments included: reading a source for its comments would need its
     * strings read too (a MIME pattern such as application/ and a star is a string, not a comment), so a comment outside those files cannot use the bare word `Json` or `wireJson`.
     */
    @Test fun everyAnswerTheClientParsesAsJsonHasASurface() {
        val sources = File(System.getProperty("agency.fixtures"), "../../android/client/src/main/kotlin")
        val files = sources.walkTopDown().filter { it.extension == "kt" }.toList()
        val code = files.associate { it.relativeTo(sources).path to it.readText() }
        val others = Regex("""\borg\.json\b|\bJsonReader\b|\bandroid\.util\.Json|\b(Gson|Moshi|ObjectMapper|JSONObject|JSONArray|JSONTokener)\b""")
        assertEquals("Another JSON parser than kotlinx.serialization's is in the client", emptyList<String>(), code.filterValues { others.containsMatchIn(it) }.keys.toList())

        val uses = code.mapValues { (_, text) -> parserTokens(text) }.filterValues { it > 0 }
        val named = "agency/android/client"
        val allowed = mapOf("pairing/DeviceChangeClient.kt" to 1, "inbox/places/PagePlaces.kt" to 2, "signin/SignInWire.kt" to 2, "node/NodeClient.kt" to 4,
            "held/HeldApprovalClient.kt" to 2, "talk/ConversationClient.kt" to 2, "organization/outcomes/OutcomesReader.kt" to 1).mapKeys { "$named/${it.key}" }
        assertEquals("The Json object or wireJson is named where it was not: give the answer a surface in WireSurfaces.kt and name the file here", allowed, uses)

        val parsed = files.flatMap { file -> Regex("""parseToJsonElement\(([^)]*)\)""").findAll(code.getValue(file.relativeTo(sources).path)).map { "${file.name}: ${it.groupValues[1]}" }.toList() }.toSet()
        val calls = mapOf(
            "SignInWire.kt: response.body" to "SignInToken",
            "HeldApprovalClient.kt: body" to "HeldTerms",
            "PagePlaces.kt: text" to "PagePlaces",
            "OutcomesReader.kt: body" to "OutcomeNumberHistory",
            "HeldApprovalClient.kt: signedApproval" to "input",
            "DeviceChangeClient.kt: signedChange" to "input",
        )
        assertEquals("Name the call in this test, and give its answer a surface in WireSurfaces.kt", calls.keys, parsed)
        assertTrue(surfaces.map { it.name }.containsAll(calls.values.filter { it != "input" } + "HeldApproval"))
    }

    private fun parserTokens(source: String): Int = Regex("""\b(Json|wireJson)\b""").findAll(source).count()

    /** A string that looks like the start of a comment hides nothing: the tokens are counted on the raw text. */
    @Test fun aStringThatLooksLikeACommentHidesNoUse() {
        val source = "val types = listOf(\"application/*\")\nval parsed = wireJson.parseToJsonElement(body)\nval note = \"*/\"; Json.parseToJsonElement(more)\nval url = \" // \"; Json.parseToJsonElement(text)"
        assertEquals(3, parserTokens(source))
    }

    @Test fun everyFixtureIsAnAnswerTheClientTakes() {
        val notTaken = mutableListOf<String>()
        for (surface in surfaces.filter { it.name != "ErrorBody" }) for ((index, tree) in surface.fixtures().withIndex()) {
            val (failure, violation) = attempt(surface, "fixture $index", tree.bytes(), surface.status ?: 200)
            if (failure != null || violation != null) notTaken += "${surface.name} fixture $index: ${failure ?: violation?.description}"
        }
        assertTrue("A fixture the client does not take, so that the cases made from it check nothing:\n" + notTaken.joinToString("\n"), notTaken.isEmpty())
    }

    @Test fun mutatedAndRandomAnswersGiveAValueOrACaughtError() {
        val violations = mutableListOf<Violation>()
        val vacuous = mutableListOf<String>()
        val keys = surfaces.flatMap { it.fixtures() }.flatMap { it.keys() }.distinct().sorted()
        for (surface in chosen) {
            val fixtures = surface.fixtures()
            var values = 0
            var refusals = 0
            for (index in (onlyCase?.let { listOf(it) } ?: (0 until cases))) {
                val random = FuzzRandom.forCase(seed, surface.name, index)
                val bytes = FuzzInput.make(fixtures, keys, random)
                val status = surface.status ?: if (random.chance(85)) 200 else random.pick(statuses)
                val (failure, violation) = attempt(surface, "case $index", bytes, status)
                if (violation != null) violations += violation
                if (failure == null) values++ else refusals++
            }
            // A run that only ever refused, or only ever took, checks nothing about the other half.
            if (only == null && fixtures.isNotEmpty() && surface.name != "ErrorBody") {
                if (values == 0) vacuous += "${surface.name}: no mutated input was taken ($refusals refused)"
                if (refusals == 0 && surface.canRefuse) vacuous += "${surface.name}: no mutated input was refused ($values taken)"
            }
        }
        assertTrue("An exception that no caller catches:\n\n" + report(violations), violations.isEmpty())
        assertTrue("A case that checks nothing:\n" + vacuous.joinToString("\n"), vacuous.isEmpty())
    }

    @Test fun everyValueOfEveryFixtureAtItsEdgesGivesAValueOrACaughtError() {
        if (onlyCase != null) return
        val violations = mutableListOf<Violation>()
        for (surface in chosen) {
            var index = 0
            for (fixture in surface.fixtures()) for (input in Edges.inputs(fixture)) {
                val (_, violation) = attempt(surface, "edge $index", input.bytes(), surface.status ?: 200)
                if (violation != null) violations += violation
                index++
            }
        }
        assertTrue("An exception that no caller catches:\n\n" + report(violations), violations.isEmpty())
    }
}
