export const unitResults = {
  title: 'KPIs',
  // the sentence goes when a unit has numbers of its own (#1509)
  scope: 'These numbers are for the whole org. Numbers for individual units are not available yet.',
  empty: {
    title: 'This unit has no results yet',
    text: 'Results are KPI numbers against a goal. Add KPIs to the org; once this unit has a goal and numbers, their trend and the outlook for the deadline will appear here.',
  },
  noNumber: 'No number has been entered yet.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitResults: typeof unitResults
  }
}
