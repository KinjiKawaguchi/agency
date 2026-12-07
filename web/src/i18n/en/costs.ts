// The costs screen.

export const costs = {
  title: 'Costs',
  funding: 'Subscriptions',
  noFunding: 'No funding sources yet.',
  kinds: { subscription: 'Subscription', apiKey: 'API key' },
  windows: { sevenDay: 'Weekly window', fiveHour: 'Five-hour window' },
  notStarted: (window: string) => `${window} has not started.`,
  left: (percent: string) => `${percent} left`,
  unknownUsage: 'The usage of this source could not be read.',
  statuses: { unused: 'Will go unused', onPace: 'On pace', willRunOut: 'Will run out' },
  verdicts: {
    unused: 'At this pace the window will not be used up before it resets. Heavier work can move here.',
    onPace: 'At this pace the window is used up around the reset.',
    willRunOut: 'The limit is reached before the reset, and every agent on this source stops until then.',
  },
  barLabel: (window: string, used: string, projected: string) => `${window}: ${used} used, about ${projected} at the reset`,
  resetLine: (when: string, relative: string, projected: string) => `Resets ${when} (${relative}). At this pace, about ${projected} by then.`,
  hitLine: (when: string) => `The limit is reached around ${when}.`,
  stale: (window: string) => `${window}: the last reading is from before the reset, so there is no forecast yet.`,
  readAt: (when: string) => `Read ${when}`,
  tokens: {
    title: (team: string) => `${team} team tokens`,
    period: 'Period',
    days: (count: number) => `${count} days`,
    estimate: 'Priced as if billed by the API. This is an estimate, not a subscription bill.',
    total: (days: number) => `Last ${days} days`,
    average: (value: string) => `${value} a day on average`,
    output: 'Output tokens',
    inputSide: (value: string) => `Input side ${value}`,
    cacheShare: 'Input read from cache',
    cacheNote: 'Higher is cheaper',
    byDay: 'Cost by day',
    byDayHint: 'Stacked by participant',
    dayTotal: (date: string, total: string) => `${date}: ${total}`,
    byParticipant: 'By participant',
    columns: { participant: 'Participant', cost: 'API-priced', output: 'Output', cacheRead: 'Cache read', inputWrite: 'Input and cache write' },
    other: 'Other',
    loading: 'Loading token use…',
    unavailable: 'This team does not report token usage.',
    couldNotAnswer: (reason: string) => `The team could not report its token usage right now: ${reason}`,
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    costs: typeof costs
  }
}
