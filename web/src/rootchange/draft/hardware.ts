import type { OrgDefinition } from '@/api/clientApi'
import type { DraftFacts, OrgChange } from './change'
import { adds, entriesOf } from './change'
import { above, entry } from './apply'
import type { ParticipantChange } from './participants'
import { conflicts } from './names'
import { settingNeedsHardware } from './settingHardware'

/** A move may take a whole subtree with it. Its boundary crosses exactly the ancestors gained or lost by its root. */
function movedAcross(org: OrgDefinition, from: string | undefined, to: string | undefined): boolean {
  const oldPath = above(org, from)
  const newPath = above(org, to)
  const delegates = [...entriesOf(org.root.delegations), ...entriesOf(org.root.agentDelegations)]
  const gained = newPath.filter((unit) => !oldPath.includes(unit))
  const lost = oldPath.filter((unit) => !newPath.includes(unit))
  return gained.some((unit) => delegates.some((delegation) => delegation.unit === unit.id))
    || lost.some((unit) => unit.weeklyBudgetUsd !== undefined || unit.plan !== undefined)
}

/** Membership of a delegated agent includes every team above it and every team that names it directly. */
function holderMoves(before: OrgDefinition, after: OrgDefinition): boolean {
  const holders = entriesOf(before.root.agentDelegations)
  return holders.some(({ agent }) => {
    const teams = (org: OrgDefinition) => above(org, entry(org.agents, agent).unit).filter((unit) => unit.team).map((unit) => unit.id)
    const had = teams(before)
    return teams(after).some((id) => !had.includes(id))
  })
}

function newAudience(org: OrgDefinition, participants: readonly ParticipantChange[]): boolean {
  return participants.some(({ kind, team, id }) => kind === 'join' &&
    (team.team?.talk?.custody.includes('browser') === true || org.root.agentDelegations?.some((one) => one.agent === id) === true))
}

/** A warning about this edit, never a permission to approve. Only the node sees all past versions and current invitations. */
export function hardwareHint(before: OrgDefinition, after: OrgDefinition, change: OrgChange, facts: DraftFacts, participants: readonly ParticipantChange[]): boolean {
  if (adds(change) && facts.pastIds === undefined) return true
  switch (change.kind) {
    case 'setAgentJob': return false
    case 'renameTeam':
    case 'setTeamNode':
    case 'removeBrowserAccess':
    case 'endDelegation':
    case 'deleteEmptyTeam': return settingNeedsHardware(before, change)
    case 'moveTeam': return movedAcross(before, entry(before.units, change.id).parent, change.parent)
      || holderMoves(before, after) || newAudience(before, participants)
    case 'moveAgent':
    case 'takeOut': return movedAcross(before, entry(before.agents, change.id).unit, change.kind === 'takeOut' ? undefined : change.unit)
      || holderMoves(before, after) || newAudience(before, participants)
    case 'addAgent':
    case 'addSeat': return conflicts(after, change.id, change.label) || conflicts(after, change.id, change.id)
      || (change.kind === 'addAgent' && newAudience(before, participants))
    case 'renameSeat': return facts.pendingSeats?.has(change.id) !== false || conflicts(after, change.id, change.label)
    case 'addTeam':
    case 'setHead': return false
  }
}
