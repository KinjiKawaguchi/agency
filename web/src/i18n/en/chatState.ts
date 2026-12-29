// What a chat says where it has something else than its messages: none yet, one awaited, one held back, or none to be read.
export const chatState = {
  awaiting: 'Waiting for a reply',
  noMessages: 'No messages yet',
  notShown: 'This reply is not shown',
  notShownWhy: 'It held text that looked like a secret.',
  notFound: 'This conversation was not found',
  notFoundWhy: 'The team does not offer a conversation with this agent, or its node could not be read.',
  toList: 'To the list of conversations',
  latestFailed: 'Could not load the latest replies',
  toNewest: 'To the newest',
  newReply: 'New reply',
  whole: { enter: 'Fill the window', leave: 'Back to size' },
  readAgain: 'Read again',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    chatState: typeof chatState
  }
}
