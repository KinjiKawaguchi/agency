// The overview screen.

export const overview = {
  title: 'Overview',
  lead: (requests: number, teams: number) =>
    requests === 0 ? 'Nothing waits for you in any team.' : `${requests} ${requests === 1 ? 'request waits' : 'requests wait'} for you, in ${teams} ${teams === 1 ? 'team' : 'teams'}.`,
  working: (working: number, total: number) => `${working} of ${total} participants working`,
  tags: { mine: 'Your turn', stuck: 'Stuck', idle: 'Idle', failed: 'Not loaded' },
  blocked: (count: number) => (count === 1 ? '1 blocked item' : `${count} blocked items`),
  usage: (amount: string) => `${amount} this week, API-priced`,
  neverRead: (reason: string) => `Not read yet: ${reason}`,
  loadFailed: (reason: string) => `Could not load this team: ${reason}`,
  funding: 'Usage limits',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    overview: typeof overview
  }
}
