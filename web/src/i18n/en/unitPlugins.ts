// A unit's plugins on the org screen, on the 目標 tab. The iPhone and Android apps take their words from here too, and some of these are said by them alone. Its Japanese follows the owner's mock v28 and docs/glossary.md; the four states of a rule and
// its figures are the proposal that is on the owner's table, and the wording of a rule that is kept follows it.
export const unitPlugins = {
  /** The part of a unit's page that holds its plugins. */
  title: 'Plugins',
  /** What the plugins of a unit are for, behind the ⓘ of the part. */
  about: 'They read the numbers that targets are set for.',
  catalog: {
    title: 'A plugin is needed to set targets',
    detail: 'Set a target and a deadline for the numbers a plugin reads.',
  },
  /** Web catalog and add sheet. Native clients use the shared attach words below. */
  webAttach: {
    title: 'Add a plugin',
    submit: 'Add',
    failed: 'The plugin was not added.',
  },
  /** Beside a plugin of an upper unit, on the units below it: where it is attached. */
  from: (unit: string) => `Attached to ${unit}`,
  /** Attaching a plugin to a unit, and detaching it: the plugins of the unit's page. */
  attach: {
    add: 'Add a plugin',
    title: 'Add a plugin',
    choose: (name: string) => `Add ${name}`,
    scope: (unit: string) => `It is attached to ${unit}. It shows on the units below too.`,
    /** A plugin in the add sheet that is attached to the unit already, and so cannot be chosen. */
    taken: (name: string) => `${name} (attached)`,
    /** What the sheet does for a plugin the node does not have yet: nothing. It becomes available only on the node's machine ("A plugin an agent writes" in docs/protocol.md). */
    notAvailable: 'A plugin this node does not have yet cannot be added here. It is added on the node’s machine: its entry goes into “plugins” in config.json, and the node is restarted. It then shows under “Can be turned on” in the settings. A plugin an agent writes comes as a request, and deciding it does not add it.',
    submit: 'Add',
    cancel: 'Cancel',
    failed: 'The plugin was not added.',
    detach: 'Detach',
    detachFailed: 'The plugin was not detached.',
    /** The way to take a plugin from the unit, in its settings. It is asked about first. */
    remove: 'Remove from the unit',
    ask: (unit: string, plugin: string) => `Detach ${plugin} from ${unit}?`,
    /** What goes with it: how it is set here, and the numbers it gives. */
    settingsGo: 'Its settings here are lost.',
    /** The same, with the sentence on the numbers after it. */
    settingsAnd: (numbers: string) => `Its settings here are lost. ${numbers}`,
    stops: (numbers: readonly string[]) => `No new numbers come in for ${numbers.join(', ')}.`,
    stopsUnread: 'Which numbers stop could not be read.',
    detaching: 'Detaching',
  },
  /** The settings of a plugin attached to the unit: how often it is read, the limits of its rules, and whether a broken rule marks the unit in the org tree. */
  settings: {
    open: 'Settings',
    title: 'Plugin settings',
    openFor: (plugin: string) => `Settings of ${plugin}`,
    interval: 'How often it is read',
    mark: 'Mark the unit in the org tree',
    save: 'Save',
    saving: 'Saving…',
    saved: 'Saved',
    saveAgain: 'Save again',
    /** After the field of a rule's limit: which way it holds, with the unit the number is in. `plain` is for a number without one, and for a span that is written with its own. */
    bound: {
      atMost: { plain: 'or less', count: 'or less', percent: '% or less', seconds: 's or less' },
      atLeast: { plain: 'or more', count: 'or more', percent: '% or more', seconds: 's or more' },
    },
    badNumber: 'Write a number, with at most 6 digits after the point: 7 or 41.5.',
    badSpan: 'Write 7d, 1.5h, 30m, or a number of seconds.',
    failed: 'The settings were not saved.',
  },
  /** What the app says of a write it did not send, or whose answer did not come. */
  write: {
    alreadyAttached: 'It is already attached to this unit.',
    changed: 'It was changed somewhere else, so please open it again.',
    notKnown: 'It is not known whether this took effect.',
    notRead: 'The plugins of this unit cannot be read just now.',
  },
  panel: {
    kind: 'Plugin',
    /** Behind the ⓘ of a plugin: what it reads, and how often. */
    about: (reads: string, every: string) => `${reads}, ${every}.`,
    /** How often the node reads it. */
    every: {
      seconds: (count: number) => `every ${count} s`,
      minutes: (count: number) => `every ${count} min`,
      hours: (count: number) => (count === 1 ? 'every hour' : `every ${count} hours`),
      days: (count: number) => (count === 1 ? 'every day' : `every ${count} days`),
    },
    /** What stands in place of a body that is not a current answer: the node has no answer to show. */
    unread: 'Cannot be read',
    uncounted: {
      nothingToCount: 'Nothing to count',
      countedElsewhere: 'Counted on another node',
      noTeamOrRepository: 'Its unit has no team or repository to count',
      sharedRepository: 'Not counted, the repository is shared',
    },
    /** Above a last good answer that is not current: when it was read, with nothing that would make it current. */
    stale: (when: string) => `This was read ${when}. It cannot be read now.`,
    staleUndated: 'This is the last answer that was read. It cannot be read now.',
    /** Why the node cannot read it: the node's own reasons, never a plugin's words. */
    reasons: {
      timedOut: 'Cannot be read: the plugin did not answer in time.',
      failed: 'Cannot be read: the plugin could not read it.',
      badAnswer: 'Cannot be read: the node did not take the plugin’s answer.',
      keyMissing: 'Cannot be read: a key the plugin uses is not set on the node.',
      settingsChanged: 'Cannot be read: the plugin’s settings changed, so attach it again.',
    },
    rules: (labels: readonly string[]) => `Rules to keep: ${labels.join('; ')}.`,
  },
  rules: {
    title: 'Rules to keep',
    /** Under the title of a unit that has no KPI target: what it keeps to is the rules of its plugins. */
    scope: 'This unit’s goal is not to raise a number but to keep the rules of its plugins.',
    states: { kept: 'Kept', broken: 'Not kept', off: 'No limit set', unknown: 'Not read' },
    now: (value: string) => `Now ${value}`,
    /** The limit in force, by the rule's kind: a maximum (`atMost`) is a limit, a minimum (`atLeast`) is a minimum. */
    limit: { atMost: (value: string) => `Limit ${value}`, atLeast: (value: string) => `Minimum ${value}` },
    noLimit: { atMost: 'No limit', atLeast: 'No minimum' },
    /** Under a broken rule: the names of the items that break it, as the plugin gave them, and how many there are in all. */
    beyond: { label: 'Not kept:', separator: ', ', count: (count: number) => `${count} in all` },
    value: {
      count: (value: string) => value,
      percent: (value: string) => `${value}%`,
      /** A span under a minute: longer ones are written in the duration units. */
      seconds: (value: string) => `${value} s`,
      ratio: (value: string) => value,
    },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitPlugins: typeof unitPlugins
  }
}
