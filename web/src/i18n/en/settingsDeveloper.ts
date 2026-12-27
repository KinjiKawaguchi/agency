// The page of the settings for what is still tried out (`pages/settings/ui/developer`).
export const settingsDeveloper = {
  use: 'Turn on developer features',
  onlyHere: 'This works in this browser only. Turning it off also brings back the usual look.',
  showLatency: 'Show the latency',
  latencyNote: 'While it is on, the menu has a page of the times that were measured.',
  choice: 'Look of the buttons that pick one',
  looks: { thumb: 'White thumb', line: 'Underline', ink: 'Black thumb', ground: 'Gray ground', joined: 'Joined frame', apart: 'Separate pills' },
  /** What the pictures of the looks have to pick from. */
  periods: { day: '1 day', week: '7 days', month: '30 days' },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsDeveloper: typeof settingsDeveloper
  }
}
