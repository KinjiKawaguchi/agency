// The settings screen: five groups of rows, and the row that is open. Its words follow the owner's table (docs/glossary.md).
export const settingsScreen = {
  title: 'Settings',
  loading: 'Reading the settings.',
  groups: { security: 'Security', connections: 'Connections', org: 'Organization', notices: 'Notifications', look: 'Display' },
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
    speed: 'The speeds the node measured, and the speeds this screen measured.',
    notices: 'What tells you that something is waiting for you.',
    look: 'How the app looks, in this browser.',
  },
  values: {
    count: (count: number) => `${count}`,
    people: (count: number) => `People ${count}`,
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
