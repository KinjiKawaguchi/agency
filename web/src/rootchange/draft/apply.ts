import type { OrgDefinition } from '@/api/clientApi'
import { printable } from '@/shared/printable'
import { adds, entriesOf, type DraftFacts, type OrgChange } from './change'
import { availableName, checkNewId } from './id'
import { applySetting } from './settings'

type Unit = NonNullable<OrgDefinition['units']>[number]

export function entry<T extends { id: string }>(items: readonly T[] | undefined, id: string): T {
  const item = items?.find((one) => one.id === id)
  if (!item) throw new Error('Unknown organization entry')
  return item
}

/** From the unit itself up to the top, including both. */
export function above(org: OrgDefinition, id: string | undefined): Unit[] {
  if (id === undefined) return []
  const path = (current: string, depth: number): Unit[] => {
    if (depth > 16) throw new Error('A team cannot be under itself or more than 16 levels deep')
    const unit = entry(org.units, current)
    return unit.parent === undefined ? [unit] : [unit, ...path(unit.parent, depth + 1)]
  }
  return path(id, 1)
}

function checked(text: string): string {
  if (!text.trim() || [...text].length > 80 || printable(text) !== text || /\p{Cs}/u.test(text)) throw new Error('Expected one printable line of up to 80 characters')
  return text
}

function teamEdit(org: OrgDefinition, edit: Extract<OrgChange, { kind: 'addTeam' | 'moveTeam' | 'setHead' }>): OrgDefinition {
  const units = entriesOf(org.units)
  if (edit.kind === 'addTeam') {
    const unit = { id: edit.id, label: checked(edit.label), ...(edit.parent === undefined ? {} : { parent: edit.parent }) }
    return { ...org, units: [...units, unit] }
  }
  const unit = entry(units, edit.id)
  if (edit.kind === 'setHead') {
    if (!org.people.some((person) => person.id === edit.head && person.kind !== 'node')) entry(org.agents, edit.head)
    return { ...org, units: units.map((one) => one === unit ? { ...one, head: edit.head } : one) }
  }
  const { parent: _parent, ...rest } = unit
  const moved = edit.parent === undefined ? rest : { ...rest, parent: edit.parent }
  return { ...org, units: units.map((one) => one === unit ? moved : one) }
}

function setAgentJob(org: OrgDefinition, edit: Extract<OrgChange, { kind: 'setAgentJob' }>): OrgDefinition {
  const agent = entry(org.agents, edit.id)
  const { job: _job, ...rest } = agent
  const next = edit.job === undefined ? rest : { ...rest, job: checked(edit.job) }
  return { ...org, agents: org.agents?.map((one) => one === agent ? next : one) }
}

/** Pick just the fields an addition writes. A caller may also have form data such as a product or instructions. */
export function apply(org: OrgDefinition, edit: OrgChange, facts: DraftFacts): OrgDefinition {
  if (adds(edit)) checkNewId(org, edit.id, facts.pastIds)
  if ('unit' in edit) entry(org.units, edit.unit)
  switch (edit.kind) {
    case 'setAgentJob': return setAgentJob(org, edit)
    case 'renameTeam': return applySetting(org, { ...edit, label: checked(edit.label) })
    case 'setTeamNode':
    case 'removeBrowserAccess':
    case 'endDelegation':
    case 'deleteEmptyTeam': return applySetting(org, edit)
    case 'addTeam':
    case 'moveTeam':
    case 'setHead': {
      const next = teamEdit(org, edit)
      if (edit.kind !== 'setHead') for (const unit of entriesOf(next.units)) above(next, unit.id)
      return next
    }
    case 'addSeat': {
      const seat = { id: edit.id, label: checked(edit.label), unit: edit.unit }
      return { ...org, seats: [...entriesOf(org.seats), seat] }
    }
    case 'renameSeat': {
      const seat = entry(org.seats, edit.id)
      return { ...org, seats: org.seats?.map((one) => one === seat ? { ...one, label: checked(edit.label) } : one) }
    }
    case 'addAgent': {
      if (edit.participant !== undefined && (!availableName(edit.participant) || !entry(org.units, edit.unit).team?.owner)) {
        throw new Error('A participant needs a valid runtime name and a team with an owner')
      }
      const job = edit.job === undefined ? {} : { job: checked(edit.job) }
      const agent = { id: edit.id, label: checked(edit.label), unit: edit.unit, ...job }
      return { ...org, agents: [...entriesOf(org.agents), agent] }
    }
    case 'takeOut':
    case 'moveAgent': {
      const agent = entry(org.agents, edit.id)
      const { unit: _unit, ...rest } = agent
      const moved = edit.kind === 'takeOut' ? rest : { ...rest, unit: edit.unit }
      return { ...org, agents: org.agents?.map((one) => one === agent ? moved : one) }
    }
  }
}
