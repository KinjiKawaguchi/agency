// What the chat lists of the iPhone, Android and desktop apps say and the list of the web does not. Their tools and tests read this file beside talk.ts; no screen of the web loads it.
export const talkNative = {
  awaitingReply: 'Waiting for a reply',
  head: {
    searchFailed: (reason: string) => `The search could not be run: ${reason}`,
    searchBefore: 'Below is the list from before the search.',
    searchAgain: 'Read again',
    teams: 'Teams',
    noMatch: 'No agent matches.',
    query: (words: string) => `“${words}”`,
    removeQuery: (words: string) => `Remove the search ${words}`,
    removeTeam: (label: string) => `Remove the team filter ${label}`,
  },
  last: (kind: 'message' | 'reply' | 'held' | 'unknown', when: string) => (kind === 'message' ? `You wrote ${when}` : kind === 'unknown' ? when : `It replied ${when}`),
  noConversation: 'Nothing written yet',
}
