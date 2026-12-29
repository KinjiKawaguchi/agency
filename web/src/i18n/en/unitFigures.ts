// Where a target stands by the unit's own numbers, and what finished work did to them.
export const unitFigures = {
  unknown: 'Unknown',
  met: 'Met',
  late: (days: number) => `${days} ${days === 1 ? 'day' : 'days'} past the date`,
  until: (date: string) => `By ${date}`,
  left: (days: number) => `, ${days} ${days === 1 ? 'day' : 'days'} left`,
  reach: (percent: number) => `${percent}% of the way to the target`,
  aboveTarget: (unit: string, value: string) => `Target of ${unit}: ${value}`,
  better: 'Better',
  worse: 'Worse',
  same: 'No change',
  since: (date: string) => `Since ${date}`,
  targetLine: (value: string) => `Target ${value}`,
  works: 'What finished work changed',
  worksAboutLabel: 'About what finished work changed',
  worksAbout: 'The numbers before the work was finished and 14 days after it. They moved over the same time, so the work may not be the reason.',
  workAboutLabel: (work: string) => `About the numbers of ${work}`,
  finished: (team: string, date: string) => `${team}, finished ${date}`,
  readableFrom: (date: string) => `Known on ${date}`,
  metCount: (count: string) => `Met ${count}`,
  lateCount: (count: string) => `Overdue ${count}`,
  unknownCount: (count: string) => `Unknown ${count}`,
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitFigures: typeof unitFigures
  }
}
