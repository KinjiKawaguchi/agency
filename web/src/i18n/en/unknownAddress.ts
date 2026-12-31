// The words of an address that no page answers. Loaded by the file that reads them.
export const unknownAddress = {
  notFound: 'This page was not found',
  toInbox: 'To the inbox',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    unknownAddress: typeof unknownAddress
  }
}
