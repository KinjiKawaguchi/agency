// The notices the app gives of what is new (requests, participants, blocked work, devices, decisions), and where they are sent.

export const notices = {
  request: (count: number, title: string, team: string) => (count === 1 ? `A request waits for you: ${title} (${team}).` : `${count} requests now wait for you.`),
  participant: (count: number, label: string) => (count === 1 ? `${label} is waiting for you.` : `${count} participants are waiting for you.`),
  blockedReasons: {
    needsDecision: 'Needs a decision',
    external: 'Waiting on an outside party',
    waitingOnPrevious: 'Waiting on earlier work',
    timeOrEquipment: 'Waiting on time or equipment',
  },
  blocked: (count: number, title: string, team: string, reason: string | undefined) => (count === 1 ? `Blocked: ${title} (${team})${reason === undefined ? '' : `: ${reason}`}.` : `${count} work items are newly blocked.`),
  aDevice: 'A device',
  device: (count: number, label: string) => (count === 1 ? `${label} asks to be added as a device.` : `${count} devices ask to be added.`),
  decision: (state: string, count: number, title: string, reason: string | undefined) => {
    const named = count === 1 && title !== '' ? ` “${title}”` : ''
    if (state === 'refused') return count === 1 ? `A decision${named} was refused${reason === undefined ? '' : `: ${reason}`}` : `${count} decisions were refused.`
    if (state === 'queued') return count === 1 ? `A decision${named} is saved, not delivered: its node cannot be reached yet.` : `${count} decisions are saved, not delivered.`
    return count === 1 ? `A decision${named} was ${state}.` : `${count} decisions were ${state}.`
  },
  // An agent's reply, worded as the push is (`PUSH_AGENT_REPLIED`): the page, the browser's notice and the phone say one event one way. Never the reply's text.
  reply: (count: number, label: string) => (count === 1 ? `AI agent “${label}” replied` : `${count} AI agents replied`),
  more: (count: number) => `${count} more things are new.`,
  // What a notice says outside the page when no title, label, or name may leave it: the iPhone's words for a push whose titles are hidden.
  hidden: {
    request: 'A request is waiting for you',
    participant: 'A participant is waiting for you',
    blocked: 'Work is blocked',
    device: 'A device is waiting to be added',
    decisionRefused: 'A decision was refused',
    reply: 'An AI agent replied',
  },
  devicesMark: (count: number) => `${count} waiting to be approved`,
  devicesUnread: 'The browsers and apps waiting to be approved cannot be read yet.',
  joinsMark: (count: number) => `${count} waiting to join`,
  joinsUnread: 'The people waiting to join cannot be read yet.',
  requestsMark: (count: number) => `${count} waiting for your answer`,
  requestsUnread: 'The requests waiting for your answer cannot be read yet.',
  /** The name of the talk entry with a number is its word and `desk.inbox.card.newReplies`; this is the sentence for a number that cannot be read, and what joins it to the word. */
  newRepliesUnread: 'The number of new replies cannot be read yet.',
  newRepliesJoin: ', ',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    notices: typeof notices
  }
}

// Android reads these labels from the source. The web renders its own settingsNotices.
export const destinations = {
  title: 'Where notices are sent',
  lead: 'Every browser and app this node sends notices to. When a device is removed, the notices to it stop by themselves; a registration that names no device stays until you stop it here, or until notices are turned off in that browser or app.',
  thisBrowser: 'this browser',
  turnOffHere: 'Turn off notices in this browser',
  loading: 'Asking the node…',
  failed: (reason: string) => `Could not read where notices are sent: ${reason}`,
  none: 'This node sends notices nowhere.',
  kinds: { browser: 'Browser', app: 'iPhone or Mac app' },
  registered: (when: string) => `registered ${when}`,
  tiedTo: (label: string) => `Tied to ${label}.`,
  tiedToNone: 'Tied to no device. It stays until you stop it.',
  tiedToGone: (id: string) => `Tied to a device that is not yours any more (${id}).`,
  stopFor: (label: string) => `Stop notices to ${label}`,
  stop: 'Stop notices',
  confirmTitle: (label: string) => `Stop notices to ${label}?`,
  confirmBody: (label: string, when: string) => `${label} (registered ${when}) will no longer get notices from this node. It registers itself again the next time that browser or app opens Agency with notices on. To stop them for good, turn notices off there, or remove its device on this screen.`,
  confirm: 'Stop notices',
  cancel: 'Cancel',
  stopping: 'Stopping…',
  stopped: (label: string) => `${label} no longer gets notices.`,
  stopFailed: 'Could not stop the notices.',
}
