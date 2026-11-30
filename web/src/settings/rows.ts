/** The rows of the settings screen, in the order the groups list them. A row is the one thing the screen says of itself in its list; what it opens to is drawn by the screen. */
export type RowId = 'browsers' | 'confirm' | 'node' | 'notices' | 'look'

export type GroupId = 'security' | 'connections' | 'notices' | 'look'

export interface RowDefinition {
  id: RowId
  group: GroupId
  /** Only a member of an org has it: a member the node hosts is left without it. */
  isForMembersOnly: boolean
}

export const ROWS: readonly RowDefinition[] = [
  { id: 'browsers', group: 'security', isForMembersOnly: false },
  { id: 'confirm', group: 'security', isForMembersOnly: false },
  { id: 'node', group: 'connections', isForMembersOnly: true },
  { id: 'notices', group: 'notices', isForMembersOnly: false },
  { id: 'look', group: 'look', isForMembersOnly: false },
]

export const GROUPS: readonly GroupId[] = ['security', 'connections', 'notices', 'look']

/** The rows a viewer has: all of them for a member of an org, and the ones that are not for members only for a guest. */
export const rowsFor = (isMember: boolean): readonly RowDefinition[] => ROWS.filter((row) => isMember || !row.isForMembersOnly)

export const isRowId = (value: string | undefined): value is RowId => ROWS.some((row) => row.id === value)
