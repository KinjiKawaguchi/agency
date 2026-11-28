// The focus of the org chart is in the address, so that it is shared and survives a reload: the org, and the node of it that the chart is rooted at.
// A unit of the chart of people (one namespace) is `unit`; in the chart of departments and teams `unit` is a department, and a team is `team`, since a
// department and a team of an org written that way may have the same id.

/** The node the chart is rooted at; none is the org itself. */
export interface ChartFocus {
  unit?: string
  team?: string
}

/** The search of `/org` for a focus of an org. */
export interface ChartSearch extends ChartFocus {
  org?: string
}

export const searchFor = (org: string, focus: ChartFocus = {}): ChartSearch => ({
  org,
  ...(focus.unit === undefined ? {} : { unit: focus.unit }),
  ...(focus.team === undefined ? {} : { team: focus.team }),
})

export const isFocused = (focus: ChartFocus): boolean => focus.unit !== undefined || focus.team !== undefined
