/** The tabs of a unit's page, in the order they are drawn. The page opens on the first the viewer may have: the tasks, and the budget or the targets where the node gives no tasks. */
export const UNIT_TABS = ['tasks', 'budget', 'goal'] as const
export type UnitTab = (typeof UNIT_TABS)[number]

/** Where an address leads that names a tab the page does not have but a link or a bookmark may still name: the tab that holds what that one held (the blocked work of the state is on the tab the page opens on, which is the tasks where the viewer has them). */
const HELD_BY: Readonly<Record<string, UnitTab>> = { results: 'goal', state: 'tasks' }

/** The tab named in the address, or the first one when it names none that exists. */
export const tabOf = (value: unknown): UnitTab => UNIT_TABS.find((tab) => tab === value) ?? (typeof value === 'string' && Object.hasOwn(HELD_BY, value) ? HELD_BY[value] : undefined) ?? UNIT_TABS[0]
