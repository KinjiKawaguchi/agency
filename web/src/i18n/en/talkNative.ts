// What the chats of the iPhone, Android and desktop apps say and the chats of the web do not. Their tools and tests read this file beside talk.ts; no screen of the web loads it.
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
  nothingWritten: 'Nothing has been written yet.',
  waitingFor: (label: string) => `Waiting for a reply from ${label}`,
  held: 'This reply was held, because it looked as if it held a secret. Its words are not shown.',
  notFound: 'There is no conversation with this agent. Its team may not offer it any more.',
  readFailed: 'The conversation could not be read just now. What is shown is what was read last.',
}
