// The words of the changes that wait for the root key's signature that a screen builds from the change's kind and fields, for the kinds beyond the four the page
// has always worded (`rootChanges.addMember` and the three after it). Types only: a language that does not word these (English, which shows the node's own English) has none.

/** Each sentence takes what it names already as the screen says it: a name from the org's definition, or the id when the name cannot be read; a text somebody wrote, unquoted. */
export interface HeldChangeWords {
  /** A seat by its id, where its name is not known. */
  claimSeat: (seat: string, label: string) => string
  /** A seat by its name, with its id (`id`) where the name alone does not tell which seat it is. */
  claimNamedSeat: (name: string, id: string | undefined, label: string) => string
  setAim: (team: string, epic: string, kpi: string) => string
  changeAim: (team: string, epic: string, from: string, to: string) => string
  clearAim: (team: string, epic: string, kpi: string) => string
  setTarget: (unit: string, kpi: string, value: string, by: string) => string
  /** The target as it is now (from the definition), said only when it could be read. */
  changeTarget: (unit: string, kpi: string, currentValue: string, currentBy: string, value: string, by: string) => string
  clearTarget: (unit: string, kpi: string) => string
  setUnitBudget: (unit: string, usd: number) => string
  changeUnitBudget: (unit: string, from: number, to: number) => string
  clearUnitBudget: (unit: string, usd: number) => string
  addKpi: (kpi: string, unit: string, better: string) => string
  /** What a new KPI is measured in, as its sentence says it. Money is said by its currency code, and US dollars (`usd`) by name. */
  kpiUnits: Record<'percent' | 'count' | 'ratio' | 'seconds' | 'usd', string>
  /** Which way a new KPI is better. */
  kpiBetter: Record<'higher' | 'lower', string>
  talkWithBrowsers: (team: string) => string
  talkWithHardwareOnly: (team: string) => string
  /** The frame of a unit's change an agent signed, with the node's own English lines (`changes`, joined with `; `) after it, unchanged. */
  unitChange: (agent: string, unit: string, changes: string) => string
}
