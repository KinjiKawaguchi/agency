export const unitBudget = {
  weekly: 'This week’s budget and spend',
  since: (date: string) => `Since ${date}`,
  noBudget: 'This unit’s weekly budget has not been set yet.',
  noSpend: 'The amount spent is not known yet.',
  differentWeeks: (names: string) => `${names} answered for a different week, so their amounts are not added to the total.`,
  partial: 'Only the amounts that could be read are shown.',
  unread: (names: string) => `The amount spent by ${names} could not be read here.`,
  otherNodes: 'The spend and subscriptions of teams on another node can be read here only when that node’s owner allows it.',
  breakdown: 'Spend breakdown',
  breakdownHint: 'The right edge of each bar is the total spent by this unit.',
  self: 'This unit itself',
  total: (amount: string) => `Total ${amount} (100%)`,
  share: (amount: string, total: string) => `${amount} of ${total} spent`,
  subscriptions: 'Subscriptions',
  subscriptionsHint: 'Subscriptions used by this node’s agents. Usage is for the last seven days. The right edge of each bar is the whole subscription allowance.',
  usedBefore: 'Currently ',
  usedAfter: ' used',
  allowance: '100% (whole allowance)',
  threshold: (percent: string) => `Threshold ${percent}`,
  usageLabel: (percent: string) => `${percent} of the allowance used`,
  thresholdLabel: (used: string, threshold: string) => `${used} of the allowance used, threshold ${threshold}`,
  overThreshold: 'The threshold has been exceeded',
  reset: (time: string) => `The allowance resets at ${time}.`,
  noUsage: 'Usage has not been read yet.',
  noSubscriptions: 'This node has no subscriptions to show.',
  notShown: 'This node does not show its subscriptions here.',
  notOffered: 'This node does not offer subscription reads.',
  unavailable: 'This node’s subscriptions could not be read.',
  unsupported: 'This node does not offer these budget or subscription reads.',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitBudget: typeof unitBudget
  }
}
