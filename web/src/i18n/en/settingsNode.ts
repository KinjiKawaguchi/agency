export const settingsNode = {
  /** The home node this page is from. */
  inUse: 'In use',
  versionUnread: 'Its version could not be read',
  rename: 'Rename this home node',
  name: 'Name',
  save: 'Save',
  cancel: 'Cancel',
  /** A home node the configuration of this one names. */
  fromNode: 'Node’s configuration',
  whyKeptTitle: (label: string) => `Why ${label} stays in the list`,
  whyKept: 'This home node’s configuration names it, so it cannot be taken off the list here.',
  remove: 'Take off the list',
  removeNamed: (label: string) => `Take ${label} off the list`,
  add: 'Add a home node',
  addAbout: 'About adding a home node',
  addWhat: 'You can then open your other home nodes from this list. You sign in, and add the browser that signs, at each home node separately.',
  address: 'Address',
  nameIfAny: 'Name (optional)',
  addNow: 'Add',
  problems: {
    empty: 'Enter the address of the home node.',
    'not-an-address': 'This is not an address. Enter it as https://agency.example.com.',
    'needs-https': 'Enter an address that starts with https. Only a node on this machine may use http.',
    'has-credentials': 'Leave any name and password out of the address.',
    own: 'This is the home node you have open.',
    'from-node': 'This home node is in the list already.',
    full: 'The list is full. Remove a home node before you add another.',
  },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsNode: typeof settingsNode
  }
}
