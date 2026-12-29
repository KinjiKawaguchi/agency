export const unitGoalAdd = {
  add: 'Add a target',
  close: 'Close',
  start: 'Set a target',
  pick: 'Choose a number for the target',
  byHand: 'Entered by hand',
  back: 'Choose another number',
  now: (value: string) => `Now ${value}`,
  target: 'Target',
  atLeast: (unit: string) => (unit === '' ? 'or more' : `${unit} or more`),
  atMost: (unit: string) => (unit === '' ? 'or less' : `${unit} or less`),
  save: 'Save',
  sourcesUnread: 'Which plugin each number comes from could not be read.',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitGoalAdd: typeof unitGoalAdd
  }
}
