export const unitGoal = {
  title: 'Targets',
  recordNumber: (name: string) => `Record a number for ${name}`,
  number: 'Number',
  scope: 'A target is the value a KPI should reach by a date, set for one unit.',
  empty: {
    title: 'This unit has no targets yet',
    text: 'A target says what a KPI should reach, and by when. Once this unit has one, it appears here with the course of the KPI’s numbers.',
  },
  target: (value: string, date: string) => `Target ${value}, by ${date}`,
  noTarget: 'This unit has no target for this KPI.',
  above: (unit: string, value: string, date: string) => `Upper unit (${unit}): target ${value}, by ${date}`,
  aboutAbove: 'A target of an upper unit is shown as a reference. A unit does not inherit it.',
  below: 'Targets of the units below',
  wholeOrg: 'Whole org',
  numbersUnread: 'The numbers of the KPIs could not be read.',
  readingsUnread: 'The readings could not be read.',
  readingsNone: 'No team of this unit has an aim yet, so there is nothing to read.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitGoal: typeof unitGoal
  }
}
