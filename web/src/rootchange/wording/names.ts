import type { OrgDefinition } from '../../api/clientApi'

/**
 * What a screen knows of the names and the present values a held change refers to, from the definitions of the orgs it has read: a unit, a team and a KPI by the name its org's definition gives
 * it, and the present target and weekly budget of a unit. Each answers nothing for what the definition does not hold or was not read, and the screen then says the id, or the node's words.
 */
export interface HeldNames {
  unit: (org: string, id: string) => string | undefined
  team: (org: string, id: string) => string | undefined
  kpi: (org: string, id: string) => string | undefined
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
  memberOf: () => undefined,
  target: () => undefined,
  budget: () => undefined,
  isReading: () => false,
}

/** The names of the definitions that were read, by the org each is of. A unit with a plan has no budget of its own (its plan's is its budget), so it has none here. */
export function namesOf(definitions: ReadonlyMap<string, OrgDefinition>, reading: ReadonlySet<string> = new Set()): HeldNames {
  const unitOf = (org: string, id: string) => definitions.get(org)?.units?.find((one) => one.id === id)
  return {
    unit: (org, id) => unitOf(org, id)?.label,
    team: (org, id) => definitions.get(org)?.teams.find((one) => one.id === id)?.label ?? unitOf(org, id)?.label,
    kpi: (org, id) => definitions.get(org)?.kpis?.find((one) => one.id === id)?.label,
    memberOf: (org, account) => definitions.get(org)?.people.find((one) => one.account === account)?.id,
    target: (org, unit, kpi) => {
      const target = unitOf(org, unit)?.targets?.find((one) => one.kpi === kpi)
      return target === undefined ? undefined : { value: String(target.value), by: String(target.by) }
    },
    budget: (org, unit) => unitOf(org, unit)?.weeklyBudgetUsd,
    isReading: (org) => reading.has(org),
  }
}
