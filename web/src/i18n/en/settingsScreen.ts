// The settings screen: five groups of rows, and the row that is open. Its words follow the owner's table (docs/glossary.md).
export const settingsScreen = {
  title: 'Settings',
  loading: 'Reading the settings.',
  groups: { security: 'Security', connections: 'Connections', org: 'Organization', notices: 'Notifications', look: 'Display', input: 'Input' },
  rows: {
    account: 'Account',
    members: 'Members',
    history: 'History',
    plugins: 'Plugins',
    browsers: 'Browsers and apps that sign',
    confirm: 'Confirm before deciding',
    node: 'Home node',
    speed: 'Node response speed',
    notices: 'Notifications and widgets',
    look: 'Colors and language',
    voice: 'Voice input',
    recoveryKey: 'Recovery key',
  },
  /** What each row says under its heading when it is open. */
  about: {
    members: 'The members of each org, their devices, the seats no one has taken yet, and what waits for the root key. Claim links are created and approved on the node that holds the root key. Other changes are made with agency on that node.',
    history: 'Every version of the org the node keeps, newest first: when the root signed it, what its signature showed, and what it changed. It is read-only, and the signature is the node’s verdict, not this page’s.',
    plugins: 'The plugins this node can run. Only the ones that are on run and can be attached to a unit. Turning one off keeps its units and settings.',
    browsers: 'These browsers and apps can sign your decisions.',
    confirm: 'Whether a confirmation comes before a decision is signed.',
    node: 'Your own gateway. Everything with the team goes through it.',
    speed: 'The speeds the node measured, and the speeds this screen measured.',
    notices: 'What tells you that something is waiting for you.',
    look: 'How the app looks, in this browser.',
    voice: 'What you say is written into the field as text. Nothing is sent until you send it.',
    recoveryKey: 'Whether the org has the key that takes it back if its root key is lost.',
  },
  values: {
    count: (count: number) => `${count}`,
    people: (count: number) => `${count} people`,
    pluginsOn: (count: number) => `${count} on`,
    connected: 'Connected',
    on: 'On',
    unavailable: 'Not available',
    off: 'Off',
    unreadable: 'Could not be read',
    notMeasured: 'Not measured',
    keyMade: 'Made',
    keyNotMade: 'Not made yet',
    keyNotKnown: 'Not known',
  },
  /** The open recovery key row: what the node says of each org's key, and the command that makes or replaces it. The key's words are never drawn. */
  recoveryKey: {
    made: (org: string) => `${org} has a recovery key.`,
    madeOn: (org: string, date: string) => `${org} has a recovery key. Made on ${date}.`,
    notMade: (org: string) => `${org} has no recovery key yet.`,
    notKnown: (org: string) => `This node did not say whether ${org} has a recovery key.`,
    toMake: 'To make it, run this on the root key’s node:',
    toReplace: 'To replace it, run this on the root key’s node:',
    words: 'The 24 recovery words appear only on the screen where the command runs. They are never shown here.',
  },
  /** Seen only by who opened the settings with `?trials=on`. */
  trial: {
    choice: 'Look of the choices (trial)',
    choiceLooks: { thumb: 'White thumb', line: 'Underline', ink: 'Black thumb', ground: 'Gray ground', joined: 'Joined frame', apart: 'Separate pills' },
  },
  voice: {
    unavailable: 'This browser cannot turn speech into text.',
    use: 'Voice input',
    language: 'Language you speak in',
    languages: { 'ja-JP': '日本語', 'en-US': 'English' },
    onDevice: 'This browser turns what you say into text itself, without sending it away.',
    note: 'This browser sends what you say to its maker’s service to turn it into text. Agency never receives the audio, and nothing is sent until you send the message.',
    agree: 'Agree',
    agreed: 'You agreed to this for this language.',
    checking: 'Checking where this browser turns speech into text.',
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
