// The settings screen: five groups of rows, and the row that is open. Its words follow the owner's table (docs/glossary.md).
export const settingsScreen = {
  title: 'Settings',
  loading: 'Reading the settings.',
  groups: { security: 'Security', connections: 'Connections', org: 'Organization', notices: 'Notifications', look: 'Display' },
  rows: {
    members: 'Members',
    history: 'History',
    browsers: 'Browsers and apps that sign',
    confirm: 'Confirm before deciding',
    node: 'Home node',
    speed: 'Node response speed',
    notices: 'Notifications and widgets',
    look: 'Colors and language',
  },
  /** What each row says under its heading when it is open. */
  about: {
    members: 'Who is in each org, their devices, the seats no one has taken yet, and what waits for the root key. It is read-only: people change through the root’s signed versions, with agency on the machine that holds the root key.',
    history: 'Every version of the org the node keeps, oldest first: when the root signed it, what its signature showed, and what it changed. It is read-only, and the signature is the node’s verdict, not this page’s.',
    browsers: 'These browsers and apps can sign your decisions.',
    confirm: 'Whether a confirmation comes before a decision is signed.',
    node: 'Your own gateway. Everything with the team goes through it.',
    speed: 'The speeds the node measured, and the speeds this screen measured.',
    notices: 'What tells you that something is waiting for you.',
    look: 'How the app looks, in this browser.',
  },
  values: {
    count: (count: number) => `${count}`,
    people: (count: number) => `${count} people`,
    connected: 'Connected',
    on: 'On',
    off: 'Off',
    unreadable: 'Could not be read',
    notMeasured: 'Not measured',
  },
  node: { address: 'Address', version: 'Version', state: 'State' },
  back: 'Settings',
  failed: { title: 'Could not be read.', retry: 'Read again' },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsScreen: typeof settingsScreen
  }
}
