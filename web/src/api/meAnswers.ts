// What the node says of itself and of the account: who the viewer is and what they reach (`GET /api/me`), and the node's release and what it understands (`GET /api/about`). They are
// read once, here, before any screen sees them: the navigation and the pages that follow all start from these two.
import type { About, Me } from './clientApi'
import { anything, count, flag, list, maybe, obj, reading, text, word } from './shape'

type Of<T> = T extends Array<infer Item> ? Item : never

const teamRef = obj<Of<Of<Me['orgs']>['teams']>>({ id: text, label: text, location: word(), viewer: maybe(text), repository: maybe(text) })

const orgRef = obj<Of<Me['orgs']>>({
  id: text,
  label: text,
  isRoot: flag,
  teams: list(teamRef),
  recovery: maybe(obj({ takesEffectAt: maybe(text), newRootKey: maybe(text), replacesRecoveryKey: maybe(flag) })),
  recoveryKey: maybe(obj({ isSet: flag, madeAt: maybe(text) })),
})

const funding = obj<Of<Me['funding']>>({
  id: text,
  label: text,
  kind: word(),
  windows: list(obj({ name: word(), lengthHours: count, utilization: count, resetsAt: text })),
  readAt: maybe(text),
})

const meShape = obj<Me>({
  account: obj({ id: text, label: text, fingerprint: text }),
  orgs: list(orgRef),
  funding: list(funding),
  hidesTitles: maybe(flag),
  nodeId: maybe(text),
  homeNodes: maybe(list(obj({ label: text, url: text }))),
  // What waits for the root's signature is read entry by entry by `entities/root-change/model/changes.ts`, which keeps what it can word and leaves out the rest: a node of another release words an entry with other fields.
  rootChanges: maybe(anything()),
  // The changes the root's node signed on a device's approval are read entry by entry where a screen shows them, as `rootChanges` are.
  rootApprovals: maybe(anything()),
  // The nodes of the owner's teams that were silent, for an app that is not pushed to (Android): no screen of the web reads them.
  teamNodeNotices: maybe(anything()),
  // A guest is taken as one in whatever shape the node says it (`entities/viewer/model/provisional.ts`), so only that it is there is asked.
  guest: maybe(anything()),
  supportsRequestGroups: maybe(flag),
})

// Of the node's own words only what the client reads is asked for: the capabilities it checks before it relies on something newer, and where it signs out. The release, the contracts
// and the floor of the apps are for the apps that must refuse a node that is too old or too new; the page does not read them.
const aboutShape = obj<Pick<About, 'capabilities' | 'signOut'>>({ capabilities: list(text), signOut: maybe(text) })

export const readMe = reading(meShape, 'account')
export const readAbout = reading<About>(aboutShape, 'node information')
