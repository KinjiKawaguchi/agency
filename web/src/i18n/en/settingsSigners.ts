// The settings' page of the devices that sign: its headings and the short lines. What each line means in full is in devicesPage and deviceCustody.

export const settingsSigners = {
  /** The page's name in the menu, whose rows are narrow. */
  short: 'Browsers and apps',
  listed: 'Added devices',
  waiting: 'Waiting for your approval',
  /** This browser, until it is added. */
  notAdded: 'This device is not added yet',
  whyAdd: 'Once it is added, you can decide and comment from it.',
  asked: 'Waiting for you to approve this device',
  askedIn: (orgs: string) => `Waiting for you to approve this device in ${orgs}`,
  updates: 'This page updates by itself once it is approved.',
  removed: 'This device was removed.',
  keyReady: 'This browser made a new key. Register it again.',
  compare: (label: string) => `Check that the code on ${label} matches this code.`,
  effect: (orgs: string, label: string) => `Approving adds it in ${orgs}. ${label} will be able to sign decisions there.`,
  approved: 'Approved',
  retry: 'The codes match: approve again',
  waitingRoot: (label: string) => `${label} is waiting for the organization’s signature`,
  finish: 'Approved here. To register it, run this command on the node that holds the root key.',
  keyGone: 'This browser’s earlier key is gone.',
  cannotSign: 'This browser cannot sign.',
  aboutKey: 'About this device’s key',
  aboutTerminal: 'About adding it in a terminal',
  /** One line of the list. */
  about: (label: string) => `About ${label}`,
  added: 'Added',
  key: 'Key kept in',
  countsAs: (where: string) => `counts as “${where}”`,
  code: 'Pairing code',
  id: 'Id',
  clearingSiteData: 'Clearing the site data also removes the key. Then register this browser again.',
  keyMayBeRemoved: 'This browser may also remove the key when it runs short of space. The key cannot be copied.',
  /** One that asks to be added. */
  asks: (label: string) => `${label} asks to be added`,
  aboutRequest: (label: string) => `About the request of ${label}`,
  cannotApprove: 'It cannot be approved here.',
  unknownCustody: (label: string) => `This screen does not recognize the key location reported by ${label}.`,
  rootToo: 'It also needs the signature of the root key’s node.',
  whyRootToo: 'Why the root key’s node has to sign too',
  /** Why a device has no button to remove it, or what became of its removal. */
  unsent: (count: number) => `${count === 1 ? '1 decision has' : `${count} decisions have`} not been sent, so it cannot be removed.`,
  onlyOne: 'It is the only one, so it cannot be removed.',
  onlyOneIn: (orgs: string) => `It is the only one in ${orgs}, so it cannot be removed.`,
  stillIn: (orgs: string) => `It is still added in ${orgs}.`,
  finishRemoval: 'To complete the removal, run this command on the node that holds the root key.',
  finishRename: 'To change the name, run this command on the node that holds the root key.',
  waitingResult: 'It will leave the list when this home node receives the result.',
  unknownResult: 'The home node did not answer. The list shows the devices as they are now.',
  removalWaits: 'The removal waits for the root key’s node to sign it.',
  removalHandedOn: 'The removal is with the root key’s node.',
  removalNotKnown: 'It is not known whether it was removed.',
  renameWaits: 'The new name waits for the root key’s node to sign it.',
  /** The picture of how one is added: the same code on both screens, and the press. */
  picture: {
    says: (asks: string, agrees: string) => `Example: ${asks} and ${agrees} show the same code. Once it is approved on ${agrees}, ${asks} says that it is added.`,
    example: 'e.g.',
    here: 'This browser',
    settings: 'Browsers and apps that sign',
    inbox: 'Inbox',
    waits: 'Waiting for approval',
    isAdded: 'Added',
    approve: 'Approve',
    approved: 'Approved',
    requests: ['Choose the color of the new screen', 'Choose the day it goes public', 'Set the budget for the month'],
  },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsSigners: typeof settingsSigners
  }
}
