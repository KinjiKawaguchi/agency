import { entriesOf } from './change'
import type { OrgDefinition } from '@/api/clientApi'
import type { OrgChange } from './change'
import { above } from './apply'

type Unit = NonNullable<OrgDefinition['units']>[number]

/** Participants may include an agent of a non-running unit above the team, or one with no unit. */
function inReach(org: OrgDefinition, team: Unit, id: string) {
  const agent = org.agents?.find((one) => one.id === id)
  if (agent?.unit === undefined || agent.unit === team.id) return true
  return above(org, team.parent).some((one) => one.id === agent.unit && one.team === undefined)
}

function reconcile(org: OrgDefinition, unit: Unit, edit: OrgChange): Unit {
  const team = unit.team
  if (!team?.owner) return unit
  const entries = Object.entries(team.participants ?? {}) // stand-in-ok(optional): a team may name just its owner
  const kept = entries.filter(([, id]) => inReach(org, unit, id))
  // A unit on the chart and a participant known by its runtime are separate choices.
  const join = edit.kind === 'addAgent' && edit.unit === unit.id ? edit.participant : undefined
  if (join === undefined && kept.length === entries.length) return unit
  if (join !== undefined && kept.some(([name]) => name === join)) throw new Error('Participant name is taken')
  const { participants: _old, ...settings } = team
  const next = join === undefined ? kept : [...kept, [join, edit.id]]
  if (next.length > 500) throw new Error('Too many team participants')
  return { ...unit, team: next.length === 0 ? settings : { ...settings, participants: Object.fromEntries(next) } }
}

export function withParticipants(org: OrgDefinition, edit: OrgChange): OrgDefinition {
  if (!['moveTeam', 'moveAgent', 'addAgent'].includes(edit.kind)) return org
  return { ...org, units: org.units?.map((unit) => reconcile(org, unit, edit)) }
}

/** A change in a team's runtime names belongs to the row that changes the agent's place. */
export interface ParticipantChange {
  kind: 'join' | 'leave'
  team: Unit
  name: string
  id: string
}

export function changedParticipants(before: OrgDefinition, after: OrgDefinition): ParticipantChange[] {
  if (before.units === after.units) return []
  const byId = new Map(before.units?.map((one) => [one.id, one.team?.participants]))
  return entriesOf(after.units).flatMap((team): ParticipantChange[] => {
    const had = byId.get(team.id)
    const has = team.team?.participants
    if (had === has) return []
    const changed = (kind: ParticipantChange['kind'], entries: typeof had, other: typeof had) =>
      // stand-in-ok(optional): absent participants mean no names on that side of the edit
      Object.entries(entries ?? {}).flatMap(([name, id]) => other?.[name] === id ? [] : [{ kind, team, name, id }])
    return [...changed('leave', had, has), ...changed('join', has, had)]
  })
}
