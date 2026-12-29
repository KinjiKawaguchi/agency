/** The weekly heading, its explanation and one-line budget notices. */
export const unitBudgetLines = {
  weekly: 'Weekly budget',
  about: 'The week runs from Monday through Sunday. Going over budget does not stop work.',
  none: 'No budget is set',
  over: 'Over budget',
  overBy: (amount: string) => `${amount} over budget`,
  overGivenBy: (amount: string) => `The budgets given out add up to ${amount} too much`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitBudgetLines: typeof unitBudgetLines
  }
}
