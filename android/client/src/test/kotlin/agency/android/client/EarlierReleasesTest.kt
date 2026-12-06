package agency.android.client

import agency.android.client.node.*
import agency.android.client.organization.readChart
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.DeviceRequest
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What earlier nodes answered (`testdata/releases/<tag>/client/`) still decodes with the readers of today. An app on a
 * phone is newer or older than its node, so a new app must read an older node's answers (`docs/compatibility.md`, "Checks
 * in CI"). Each file is read the way the app reads it: a field the app does not know is ignored, and a field it needs
 * that an older node did not say fails.
 */
class EarlierReleasesTest {
    /** The answers the app never reads, by the file's name: the web client's alone, and what the node says about a write the app only takes the status of. */
    private val notReadByTheApp = setOf(
        "activity", "decision-entry", "decision-log", "decision-log-member", "decision-result", "decision-result-kept",
        "decision-result-queued", "device-change-result", "device-change-result-queued", "evaluation", "org",
        "org-in-units", "org-members", "org-members-in-units", "push-subscription", "push-subscription-list",
        "push-token", "push-token-list", "push-vapid", "tickets", "usage",
    )

    private class Answer(val tag: String, val name: String, val body: String)

    private fun answers(): List<Answer> {
        val releases = File(System.getProperty("agency.releases")).listFiles { file -> file.isDirectory }.orEmpty()
        return releases.sortedBy { it.name }.flatMap { release ->
            File(release, "client").listFiles { file -> file.extension == "json" }.orEmpty().sortedBy { it.name }
                .map { Answer(release.name, it.nameWithoutExtension, it.readText()) }
        }
    }

    /** Reads `answer` as the app does, or returns false when the app has no reader named for the file. */
    private fun read(answer: Answer): Boolean {
        val name = answer.name
        when {
            name == "me" || name.startsWith("me-") -> fixtureClient(me = answer.body).organizations()
            name.startsWith("team-snapshot-") -> {
                val me = answers().first { it.tag == answer.tag && it.name == "me" }.body
                fixtureClient(me = me, snapshot = answer.body).inbox()
            }
            name.startsWith("org-chart") -> readChart(answer.body)
            name.startsWith("device-list") -> clientAnswering("/api/devices", answer.body).devices()
            name == "device-request" -> decode<DeviceRequest>(answer.body)
            name == "session" -> clientAnswering("/api/session", answer.body).decisionTime()
            name == "error" -> assertNotNull(nodeError(answer.body))
            else -> return false
        }
        return true
    }

    private fun clientAnswering(path: String, body: String): NodeClient = NodeClient(NodeTransport { asked, _, _ ->
        NodeResponse(200, if (asked == path) body else error("Unexpected path $asked"))
    }, release)

    @Test fun theAnswersOfEarlierReleasesAreKeptAndEachHasTheAnswerOfMe() {
        val kept = answers()
        assertFalse("no answer of an earlier release is kept", kept.isEmpty())
        for (tag in kept.map { it.tag }.distinct()) {
            assertTrue("$tag has no answer of me", kept.any { it.tag == tag && it.name == "me" })
        }
    }

    @Test fun everyKeptAnswerHasAReaderOrIsNamedAsOneTheAppNeverReads() {
        val unnamed = answers().filter { it.name !in notReadByTheApp && !isNamed(it.name) }
        assertEquals("name the file in `read`, or in `notReadByTheApp`", emptyList<String>(), unnamed.map { "${it.tag}/${it.name}" })
    }

    @Test fun everyNamedAnswerIsOneTheAppReadsAndTheListIsExact() {
        val read = answers().filter { isNamed(it.name) }.map { it.name }.toSet()
        assertEquals("a file named in `notReadByTheApp` that the app reads", emptySet<String>(), notReadByTheApp.intersect(read))
        assertEquals("a name in `notReadByTheApp` that no release keeps", emptySet<String>(),
            notReadByTheApp - answers().map { it.name }.toSet())
    }

    @Test fun everyKeptAnswerThatTheAppReadsIsRead() {
        val failures = answers().filter { it.name !in notReadByTheApp }.mapNotNull {
            runCatching { read(it) }.exceptionOrNull()?.let { failure -> "${it.tag}/${it.name}: $failure" }
        }
        assertEquals(emptyList<String>(), failures)
    }

    /** Whether `read` has a reader for the file's name: an empty answer fails for a name it knows, and returns false for one it does not. */
    private fun isNamed(name: String): Boolean = runCatching { read(Answer("", name, "")) }.fold({ it }, { true })
}
