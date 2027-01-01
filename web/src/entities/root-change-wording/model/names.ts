import type { OrgDefinition } from '@/api/clientApi'
import { printable } from '@/shared/printable'

/** A seat's name as it is shown, and whether it alone tells which seat is meant. */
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
  memberOf: () => undefined,
  target: () => undefined,
  budget: () => undefined,
  isReading: () => false,
}

const shownName = (label: string): string => printable(label).trim()

/** The name of a seat among the seats of its org, compared as the names are shown. A name that reads as the id of another seat does not tell which is meant either. */
function seatNameIn(seats: OrgDefinition['seats'], id: string): SeatName | undefined {
  const seat = seats?.find((one) => one.id === id)
  const name = seat === undefined ? '' : shownName(seat.label)
  if (name === '') return undefined
  return { name, isAlone: seats?.some((one) => one.id !== id && (shownName(one.label) === name || one.id === name)) === false }
}

/** The names of the definitions that were read, by the org each is of. A unit with a plan has no budget of its own (its plan's is its budget), so it has none here. */
export function namesOf(definitions: ReadonlyMap<string, OrgDefinition>, reading: ReadonlySet<string> = new Set()): HeldNames {
  const unitOf = (org: string, id: string) => definitions.get(org)?.units?.find((one) => one.id === id)
  return {
    unit: (org, id) => unitOf(org, id)?.label,
    team: (org, id) => definitions.get(org)?.teams.find((one) => one.id === id)?.label ?? unitOf(org, id)?.label,
    kpi: (org, id) => definitions.get(org)?.kpis?.find((one) => one.id === id)?.label,
    seat: (org, id) => seatNameIn(definitions.get(org)?.seats, id),
    memberOf: (org, account) => definitions.get(org)?.people.find((one) => one.account === account)?.id,
    target: (org, unit, kpi) => {
      const target = unitOf(org, unit)?.targets?.find((one) => one.kpi === kpi)
      return target === undefined ? undefined : { value: String(target.value), by: String(target.by) }
    },
    budget: (org, unit) => unitOf(org, unit)?.weeklyBudgetUsd,
    isReading: (org) => reading.has(org),
  }
}
