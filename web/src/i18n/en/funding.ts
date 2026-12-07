// What a subscription's card says of a window's pace and reset, and of the same account reported twice. The words of the card's kinds, windows and verdicts are the costs area's.
export const funding = {
  reachesThreshold: (percent: string, time: string) => `Expected to reach ${percent} at ${time}`,
  reachesThresholdTitle: 'When this pace reaches the threshold',
  limitTitle: 'When this pace uses up the whole allowance',
  expected: (percent: string) => `About ${percent} by the reset`,
  expectedTitle: 'Expected by the reset',
  noPace: 'No pace yet',
  noPaceTitle: 'Not enough readings to tell the pace yet',
  over: (percent: string) => `Over ${percent}`,
  resets: (when: string) => `Resets ${when}`,
  resetsIn: (when: string, left: string) => `Resets ${when} (${left} left)`,
  same: (source: string, node: string) => `Same as ${source} on ${node}`,
  sameTitle: 'The node’s own word; it cannot be checked',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    funding: typeof funding
  }
}
