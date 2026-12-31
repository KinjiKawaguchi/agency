// The outcomes screen.

export const outcomes = {
  title: 'Outcomes',
  lead: 'The numbers of what the org’s work achieves, and how they stood around the day each piece of work shipped. Only you see this page: the numbers stay on this node.',
  note: 'The figures are for reading how a measure moves, not for accounting.',
  org: 'Organization',
  period: 'Period',
  days: (count: number) => `${count} days`,
  retry: 'Try again',
  measures: 'Measures',
  noNumbers: 'No number in this period.',
  lastNumber: (value: string, date: string) => `Last number: ${value}, ${date}.`,
  lastNumberIn: (date: string) => `Last number entered: ${date}`,
  higher: 'Higher is better.',
  lower: 'Lower is better.',
  trend: (label: string) => `${label}, over the period`,
  // The next two are the Android app's.
  chartNoData: 'No number',
  listed: 'Numbers',
  movement: {
    rose: 'rose',
    fell: 'fell',
    unchanged: 'unchanged',
    better: 'better',
    worse: 'worse',
    lead: (word: string) => `${word.charAt(0).toUpperCase()}${word.slice(1)}`,
    // `change` has its sign; `size` is the same without it, for a language whose sentence says the direction in words.
    from: (word: string, change: string, base: string, date: string, _size: string) => `${word.charAt(0).toUpperCase()}${word.slice(1)} ${change} since ${date} (${base}).`,
    same: (base: string, date: string) => `Unchanged since ${date} (${base}).`,
  },
  cost: {
    title: 'Cost on the same days',
    series: 'Cost',
    day: (date: string, cost: string) => `${date}: ${cost}`,
    unavailable: 'The cost of these days could not be read.',
    none: 'No cost is reported for these days.',
    noCost: 'no cost reported',
    partial: (count: number) => `Without ${count} ${count === 1 ? 'team' : 'teams'} that could not report.`,
  },
  enter: {
    open: 'Enter a number',
    close: 'Close',
    day: 'Day',
    value: 'Number',
    note: 'Note (optional)',
    save: 'Save',
    saving: 'Saving…',
    saved: (value: string, date: string) => `Saved ${value} for ${date}.`,
    hint: {
      money: (currency: string) => `In ${currency}.`,
      percent: 'In percent: 41.5 is 41.5%.',
      count: 'A plain count.',
      ratio: 'A plain number: 1.5 is 1.5×.',
      seconds: 'In seconds.',
      unknown: 'A plain number.',
    },
    again: 'A second number for the same day replaces the first in every reading; the first stays in the history.',
    problems: {
      date: 'The day must be a real day, at most one day ahead of today and not older than ten years.',
      value: 'The number must be written with digits (a minus sign and a point are fine) and be at most 1,000,000,000,000,000 in size.',
      note: 'The note is at most 200 characters and has no control character.',
    },
    full: 'This measure already has 5,000 numbers, the most the node keeps.',
    forbidden: 'Only the owner can enter numbers.',
  },
  history: {
    show: 'Show history',
    hide: 'Hide history',
    showFor: (name: string) => `Show history for ${name}`,
    hideFor: (name: string) => `Hide history for ${name}`,
    title: 'History',
    empty: 'No number has been entered yet.',
    manual: 'Entered by hand',
    connector: (name: string) => `From ${name}`,
    enteredOn: (when: string) => `entered ${when}`,
    replaced: 'Replaced by a later entry',
  },
  readings: {
    title: 'Readings',
    lead: 'For each aim of a team’s plan: how the measure stood before the work shipped and after it. It is arithmetic on your numbers, a correlation and never a cause.',
    none: 'No team of this org has an aim yet, so there is nothing to read.',
    team: (label: string) => `${label} team`,
    shipped: (date: string) => `Shipped ${date}`,
    aimedAt: (kpi: string) => `Aim: ${kpi}`,
    ready: (before: string, beforeDate: string, after: string, afterDate: string) => `Before it shipped ${before} (${beforeDate}) → after it ${after} (${afterDate})`,
    correlation: 'The figure moved after the work shipped. That does not say the work moved it.',
    overlap: (projects: string) => `Cannot be told apart from: ${projects}, which shipped in the same span.`,
    states: {
      notShipped: 'Not shipped yet: nothing to compare.',
      shipDateUnknown: 'The day it shipped is not known, so nothing is guessed.',
      noBaseline: (date: string) => `No number in the 90 days before it shipped. Enter one dated on or before ${date}.`,
      tooEarly: (date: string) => `Too early: a change needs 14 days to show. It can be read from ${date}.`,
      noFollowUp: 'No number in the 90 days after it shipped, so there is nothing to compare, and there will not be.',
      tooFew: (points: number, needs: number) => `Not enough numbers: ${points} of ${needs} around the day it shipped.`,
      unknown: 'This reading is in a form this version cannot show.',
    },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    outcomes: typeof outcomes
  }
}
