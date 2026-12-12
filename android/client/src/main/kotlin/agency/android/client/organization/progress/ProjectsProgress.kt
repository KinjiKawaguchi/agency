package agency.android.client.organization.progress

import agency.android.client.node.Failure

/**
 * How far each project of one org moved in the last 24 hours (docs/protocol.md, "Progress by project"), read only from the
 * admitted home node, for the owner. Nothing here counts progress: the node did.
 */
fun interface ProjectProgressReads { fun read(org: String): ProgressRead }

sealed interface ProgressRead {
    data class Ready(val answer: ProjectsProgress) : ProgressRead
    /** No progress to show: a guest, a node without `projectProgress`, an org of no account, or one that answered 403 or 404. */
    data object Denied : ProgressRead
    data class Failed(val reason: Failure) : ProgressRead
}

/**
 * The node's answer. `windowHours` are the ends of the windows, rising (the first is the last hour); each project has one
 * count for each, the most recent first. A project the node does not list moved in none of them. `unavailable` names the
 * teams whose projects are missing, not still; `cut` the teams whose oldest windows count less than happened (empty when
 * the node names none). The node's reasons for `unavailable` are not kept: no screen says them.
 */
data class ProjectsProgress(val org: String, val generatedAt: String, val windowHours: List<Int>,
    val projects: List<ProjectProgress>, val unavailable: List<String>, val cut: List<String>)

/**
 * `project` is the epic's item reference, as the org's tickets name it; `lastAt` the time of its last progress item;
 * `doneIn24Hours` how many of its tasks became done in the 24 hours and are done now, not the tasks it has done in all; null when
 * the node gave none (a node of an older release does not count them), which is not 0. `doneCounts` is the same tasks by the window each
 * became done in, one count for each window, the most recent first, adding up to `doneIn24Hours`; null when the node gave none (a node that
 * does not list `projectDoneWindows`), which is not zeros.
 */
data class ProjectProgress(val team: String, val project: String, val counts: List<Int>, val lastAt: String, val doneIn24Hours: Int?,
    val doneCounts: List<Int>?)
