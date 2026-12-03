// Where a device keeps its key, as the screen of devices says it (docs/protocol.md, "Key custody").

export const deviceCustody = {
  where: { hardware: 'hardware', browser: 'browser', file: 'file' } satisfies Record<'hardware' | 'browser' | 'file', string>,
  thisBrowserSays: 'This browser says its key is kept in “browser”: a key that cannot be copied out of it. The device that approves it sees that.',
  claims: (where: string) => `This device says its key is kept in “${where}”. Agency cannot check this.`,
  claimsNothing: 'This device does not say where its key is kept. It counts as a file key.',
  claimsUnknown: 'This device named a place for its key that this screen has no word for, so it cannot be approved here.',
  via: {
    access: (email: string | undefined) => (email === undefined ? 'This request reached the node through an Access sign-in.' : `This request reached the node through an Access sign-in (${email}).`),
    oidc: (subject: string | undefined) => (subject === undefined ? 'This request reached the node through an OIDC sign-in.' : `This request reached the node through an OIDC sign-in (${subject}).`),
    local: 'This request reached the node directly from the machine it runs on, with no sign-in.',
    notRecorded: 'How this request reached the node was not recorded.',
    unknown: 'How this request reached the node is in a form this screen does not know.',
  },
  codeIsTheCheck: 'The code is the check: approve a device only when you are looking at it, with this code on its screen.',
  holdsHere: (mine: string, theirs: string) => `Approving it here waits for the root key’s node to sign it: this device’s key counts as “${mine}”, which ranks below “${theirs}”.`,
  keptIn: (where: string) => `key kept in “${where}”`,
  keptInUnstated: (where: string) => `key counts as kept in “${where}”`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    deviceCustody: typeof deviceCustody
  }
}
