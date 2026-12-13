package agency.android.organization.convergence

import agency.android.client.inbox.ReasonCode
import agency.android.client.organization.convergence.*

/** The four ways a node is shown: up to date, late with a team in each state, unreachable with a code, and not offering the read. */
internal fun answer(org: String = "acme", newest: Long = 7, since: String? = "2026-12-13T09:00:00Z", tookAt: String? = since) = OrgConvergence(org, NewestVersion(newest, since), listOf(
    ConvergenceNode("https://home.example", "Home", true, NodeConvergenceState.Read(7, tookAt, false, listOf(TeamConvergence("app", TeamState.Running(7))))),
    ConvergenceNode("https://lab.example", "Lab", false, NodeConvergenceState.Read(6, null, true, listOf(
        TeamConvergence("app", TeamState.Running(null)), TeamConvergence("site", TeamState.NotStarted), TeamConvergence("docs", TeamState.NotConfigured),
        TeamConvergence("odd", TeamState.Unknown)))),
    ConvergenceNode("https://gone.example", "Gone", false, NodeConvergenceState.Unreachable("It did not answer.", ReasonCode.COULD_NOT_REACH)),
    ConvergenceNode("https://old.example", "Old", false, NodeConvergenceState.NotOffered("0.4.1"))))
