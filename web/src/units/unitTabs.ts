/** The tabs of a unit's page, in the order they are drawn. */
export const UNIT_TABS = ['state', 'tasks', 'budget', 'goal', 'results'] as const
export type UnitTab = (typeof UNIT_TABS)[number]

/** The tab named in the address, or the first one when it names none that exists. */
export const tabOf = (value: unknown): UnitTab => UNIT_TABS.find((tab) => tab === value) ?? UNIT_TABS[0]
