// A unit's plugins on the org screen: the rules to keep on the 目標 tab and the mark in the tree. Its Japanese follows the owner's mock v28 and docs/glossary.md; the four states of a rule and
// its figures are the proposal that is on the owner's table, and the wording of a rule that is kept follows it.
export const unitPlugins = {
  rules: {
    title: 'Rules to keep',
    /** Under the title of a unit that has no KPI target: what it keeps to is the rules of its plugins. */
    scope: 'This unit’s goal is not to raise a number but to keep the rules of its plugins.',
    states: { kept: 'Kept', broken: 'Not kept', off: 'No limit set', unknown: 'Not read' },
    now: (value: string) => `Now ${value}`,
    limit: (value: string) => `Limit ${value}`,
    noLimit: 'No limit',
    /** Under a broken rule: the names of the items that break it, as the plugin gave them, and how many there are in all. */
    beyond: { label: 'Not kept:', separator: ', ', count: (count: number) => `${count} in all` },
    /** Where the rule is of a plugin attached to a unit above. */
    from: (unit: string) => `Attached to ${unit}`,
    value: {
      count: (value: string) => value,
      percent: (value: string) => `${value}%`,
      /** A span under a minute: longer ones are written in the duration units. */
      seconds: (value: string) => `${value} s`,
      ratio: (value: string) => value,
    },
  },
  mark: {
    title: 'A rule of a plugin is not kept',
    label: 'A rule is not kept',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitPlugins: typeof unitPlugins
  }
}
