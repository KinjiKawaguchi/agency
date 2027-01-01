import type { OrgDefinition } from '@/api/clientApi'
import { printable } from '@/shared/printable'

/** A seat's name as it is shown, and whether it alone tells which seat is meant: without that its id stands beside it. */
export interface SeatName {
  name: string
  isAlone: boolean
}

/**
 * What a screen knows of the names and the present values a held change refers to, from the definitions of the orgs it has read: a unit, a team and a KPI by the name its org's definition gives
 * it, and the present target and weekly budget of a unit. Each answers nothing for what the definition does not hold or was not read, and the screen then says the id, or the node's words.
 */
export interface HeldNames {
  unit: (org: string, id: string) => string | undefined
  team: (org: string, id: string) => string | undefined
  kpi: (org: string, id: string) => string | undefined
  /** A seat that no one has taken yet. */
  seat: (org: string, id: string) => SeatName | undefined
  /** The number of the version the names of the org are from. */
  version: (org: string) => number | undefined
  /** The id in the org of the person whose account it is: a held change of a device carries the account, and another person may have an id that reads the same. */
  memberOf: (org: string, account: string) => string | undefined
  /** The unit's present target for a KPI. */
  target: (org: string, unit: string, kpi: string) => { value: string; by: string } | undefined
  /** The unit's present weekly budget in whole US dollars. */
  budget: (org: string, unit: string) => number | undefined
  /** Whether the org's definition is still being read for the first time: its names are not known yet, which is not that it holds none. */
  isReading: (org: string) => boolean
}

/** Nothing is known: every name is the id, and no present value is said. */
export const NO_NAMES: HeldNames = {
  unit: () => undefined,
  team: () => undefined,
  kpi: () => undefined,
  seat: () => undefined,
  version: () => undefined,
  memberOf: () => undefined,
  target: () => undefined,
  budget: () => undefined,
  isReading: () => false,
}

const shownName = (label: string): string => printable(label).trim()

/** What the sentence itself puts around a name and an id: a name that holds one could read as the name and the id of somebody else. */
const SENTENCE_MARKS = /[「」（）]/

/**
 * The name of a seat in its org. It stands alone only where nobody else could be meant by it: no other seat, member or external party has the same name, as the names are shown, or has it for
 * an id, and it holds none of the marks of the sentence.
 */
function seatNameIn(definition: OrgDefinition | undefined, id: string): SeatName | undefined {
  if (definition === undefined) return undefined
  const { seats, people, externals } = definition
  const seat = seats?.find((one) => one.id === id)
  const name = seat === undefined ? '' : shownName(seat.label)
  if (name === '') return undefined
  const others = [seats?.filter((one) => one.id !== id), people, externals].flatMap((listed): readonly { id: string; label: string }[] => listed ?? [] /* stand-in-ok(optional): the definition leaves an empty list out */)
  return { name, isAlone: !SENTENCE_MARKS.test(name) && !others.some((one) => one.id === name || shownName(one.label) === name) }
}

/** The names of the definitions that were read, by the org each is of. A unit with a plan has no budget of its own (its plan's is its budget), so it has none here. */
export function namesOf(definitions: ReadonlyMap<string, OrgDefinition>, reading: ReadonlySet<string> = new Set()): HeldNames {
  const unitOf = (org: string, id: string) => definitions.get(org)?.units?.find((one) => one.id === id)
  return {
    unit: (org, id) => unitOf(org, id)?.label,
    team: (org, id) => definitions.get(org)?.teams.find((one) => one.id === id)?.label ?? unitOf(org, id)?.label,
    kpi: (org, id) => definitions.get(org)?.kpis?.find((one) => one.id === id)?.label,
    seat: (org, id) => seatNameIn(definitions.get(org), id),
    version: (org) => definitions.get(org)?.version,
    memberOf: (org, account) => definitions.get(org)?.people.find((one) => one.account === account)?.id,
    target: (org, unit, kpi) => {
      const target = unitOf(org, unit)?.targets?.find((one) => one.kpi === kpi)
      return target === undefined ? undefined : { value: String(target.value), by: String(target.by) }
    },
    budget: (org, unit) => unitOf(org, unit)?.weeklyBudgetUsd,
    isReading: (org) => reading.has(org),
  }
}
