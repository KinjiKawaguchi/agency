import type { OrgTicketsAnswer } from '../../api/ticketsAnswers'

/**
 * The refs of every task and project a member holds, in any state (the backlog and the done ones too), by the name each team's runtime gives them (`names`, a team's key
 * `org/team` to that name): the moves of those are theirs to show. A team that does not name them gives none.
 */
export function heldRefs(answer: OrgTicketsAnswer, names: ReadonlyMap<string, string>): ReadonlySet<string> {
  const refs = new Set<string>()
  for (const team of answer.teams) {
    const name = names.get(`${answer.org}/${team.team}`)
    if (name === undefined) continue
    for (const epic of team.epics) {
      if (epic.assignee === name) refs.add(epic.ref)
      for (const child of epic.children) if (child.assignee === name) refs.add(child.ref)
    }
    for (const ticket of team.withoutEpic) if (ticket.assignee === name) refs.add(ticket.ref)
  }
  return refs
}
