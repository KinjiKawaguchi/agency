// The words of the talk window, the conversation that stays on every page. The conversation's own words are the Talk area's (`talk`); these are the window's controls and its names.
export const talkWindow = {
  /** What a screen reader says of the window; also the word of the launcher that stays after the window is closed. */
  name: 'Talk',
  close: 'Close',
  back: 'Back to the conversation',
  dock: 'Dock to the side',
  float: 'Float',
  minimize: 'Minimize',
  choose: 'Choose a conversation',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    talkWindow: typeof talkWindow
  }
}
