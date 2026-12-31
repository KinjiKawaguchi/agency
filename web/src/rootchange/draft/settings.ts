import type { OrgDefinition } from '@/api/clientApi'
import { entriesOf, type OrgChange } from './change'

type Unit = NonNullable<OrgDefinition['units']>[number]

export type TeamSetting =
  | { kind: 'renameTeam'; id: string; label: string }
  | { kind: 'setTeamNode'; id: string; node: string }
  | { kind: 'removeBrowserAccess'; id: string }
  | { kind: 'endDelegation'; id: string; account: string }
  | { kind: 'endDelegation'; id: string; agent: string }
  | { kind: 'deleteEmptyTeam'; id: string }

/** The supplied team address is a signed origin. Its node entry uses the spelling of home_node_origin. */
export function runningNode(org: OrgDefinition, address: string) {
  const origin = address.toLowerCase().replace(/\/$/, '').replace(/:(\d+)$/, (_, digits: string) => {
    const port = Number(digits)
    return port === (address.startsWith('https:') ? 443 : 80) ? '' : ':' + port
  })
  return org.nodes?.find((node) => node.origin === origin)
}

/** A node keeps its place among the choices even after the draft moves its last team. */
export function runningNodes(base: OrgDefinition): readonly string[] {
  return [...new Set(entriesOf(base.units).flatMap((unit) => unit.team === undefined ? [] : [unit.team.node]))]
}

/** Replay and undo always use the signed base, before any node moves. */
export function checkNode(base: OrgDefinition, edit: OrgChange): void {
  if (edit.kind === 'setTeamNode' && !runningNodes(base).includes(edit.node)) throw new Error('Unknown running node')
}

/** A team named by a delegation cannot disappear while the delegation remains. */
export function canDeleteTeam(org: OrgDefinition, id: string): boolean {
  return org.units?.some((unit) => unit.id === id) === true
    && !org.units.some((unit) => unit.parent === id)
    && !org.people.some((person) => person.unit === id)
    && !org.seats?.some((seat) => seat.unit === id)
    && !org.agents?.some((agent) => agent.unit === id)
    && !org.units.some((unit) => unit.id === id && unit.team?.participants && Object.keys(unit.team.participants).length > 0)
    && !org.root.delegations?.some((one) => one.unit === id)
    && !org.root.agentDelegations?.some((one) => one.unit === id || one.units.includes(id))
}

function endDelegation(org: OrgDefinition, edit: Extract<TeamSetting, { kind: 'endDelegation' }>): OrgDefinition {
  if ('agent' in edit) {
    const { agentDelegations, ...root } = org.root
    if (agentDelegations?.some((one) => one.under === edit.id)) throw new Error('A delegation depends on this one')
    const left = agentDelegations?.filter((one) => one.unit !== edit.id || one.agent !== edit.agent)
    if (!left || left.length + 1 !== agentDelegations?.length) throw new Error('Expected one delegation to this agent')
    return { ...org, root: left.length === 0 ? root : { ...root, agentDelegations: left } }
  }
  const { delegations, ...root } = org.root
  const left = delegations?.filter((one) => one.unit !== edit.id || one.account !== edit.account)
  if (!left || left.length + 1 !== delegations?.length) throw new Error('Expected one delegation to this member')
  return { ...org, root: left.length === 0 ? root : { ...root, delegations: left } }
}

/** A setting never adds a team runtime, expands who may write, or names a new node. */
function changeTeam(unit: Unit, edit: TeamSetting): Unit {
  if (edit.kind === 'renameTeam') return { ...unit, label: edit.label }
  const { team } = unit
  if (team === undefined) throw new Error('Expected a team with a runtime')
  if (edit.kind === 'setTeamNode') {
    return { ...unit, team: { ...team, node: edit.node } }
  }
  if (edit.kind === 'removeBrowserAccess' && team.talk?.custody.includes('browser')) {
    return { ...unit, team: { ...team, talk: { ...team.talk, custody: ['hardware'] } } }
  }
  throw new Error('Unavailable team setting')
}

export function applySetting(org: OrgDefinition, edit: TeamSetting): OrgDefinition {
  const unit = org.units?.find((one) => one.id === edit.id)
  if (!unit) throw new Error('Unknown team')
  if (edit.kind === 'endDelegation') return endDelegation(org, edit)
  if (edit.kind === 'deleteEmptyTeam') {
    if (!canDeleteTeam(org, edit.id)) throw new Error('Cannot delete a team with members, subteams or delegations')
    const { units, ...rest } = org
    const left = entriesOf(units).filter((one) => one !== unit)
    return left.length === 0 ? rest : { ...rest, units: left }
  }
  const next = changeTeam(unit, edit)
  return { ...org, units: org.units?.map((one) => one === unit ? next : one) }
}
