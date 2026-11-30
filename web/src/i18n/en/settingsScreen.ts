// The settings screen: four groups of rows, and the row that is open. Its words follow the owner's table (docs/glossary.md).
export const settingsScreen = {
  title: 'Settings',
  loading: 'Reading the settings.',
  groups: { security: 'Security', connections: 'Connections', notices: 'Notifications', look: 'Display' },
  rows: {
    browsers: 'Browsers and apps that sign',
    confirm: 'Confirm before deciding',
    node: 'Home node',
    speed: 'Node response speed',
    notices: 'Notifications and widgets',
    look: 'Colors and language',
  },
  /** What each row says under its heading when it is open. */
  about: {
    browsers: 'These browsers and apps can sign your decisions.',
    confirm: 'Whether a confirmation comes before a decision is signed.',
    node: 'Your own gateway. Everything with the team goes through it.',
    speed: 'How fast the node answered, as it measured, and as the clients reported.',
    notices: 'What tells you that something is waiting for you.',
    look: 'How the app looks, in this browser.',
  },
  values: {
    count: (count: number) => `${count}`,
    connected: 'Connected',
    on: 'On',
    off: 'Off',
    unreadable: 'Could not be read',
    notMeasured: 'Not measured',
  },
  node: { address: 'Address', version: 'Version', state: 'State' },
  back: 'Settings',
  failed: { text: 'Could not be read: the home node does not answer.', retry: 'Read again' },
  look: { theme: 'Color', language: 'Language' },
}
