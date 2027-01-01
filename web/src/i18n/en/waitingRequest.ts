// Whose reply a request waits for, in the line that names it: beside a message, under a task and in the head of the request. Loaded by the files that read them.
export const waitingRequest = {
  mine: 'Waiting for a reply',
  another: 'Waiting for another member’s reply',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    waitingRequest: typeof waitingRequest
  }
}
