// Installing the app.

export const install = {
  title: 'Install the app',
  lead: 'Add Agency to this device as an app: it opens in a window of its own and keeps the sign-in of this browser.',
  button: 'Install Agency',
  safari: 'In Safari on a Mac, choose File, then Add to Dock.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    install: typeof install
  }
}
