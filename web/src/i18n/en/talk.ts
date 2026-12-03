// The words of the Talk page and of a conversation with an agent. The names are the glossary's (docs/glossary.md, "Conversations with agents").
export const talk = {
  title: 'Agents you can talk to',
  lead: 'Write to an agent of one of your teams. Its reply comes back here.',
  unavailable: 'This node does not offer conversations with agents.',
  empty: 'No agent of your teams takes messages yet. A team’s harness has to be set to take them.',
  teamsMissing: 'These teams could not be read, so their agents are not listed:',
  missing: (org: string, team: string) => `${org} / ${team}`,
  list: 'Agents',
  open: (label: string) => `Open the conversation with ${label}`,
  talkTo: 'Talk to',
  talkToNamed: (label: string) => `Talk to ${label}`,
  awaitingReply: 'Waiting for a reply',
  // The head of the list: the search and the team choices are icon buttons (the words of the icons name them), what is counted is an icon and a number.
  head: {
    searchHint: 'Names and teams',
    searchHintNode: 'Names, teams and messages',
    searching: 'Searching…',
    searchFailed: 'The search could not be run.',
    searchAgain: 'Read again',
    teams: 'Teams',
    agents: (count: number, shown: string) => `${shown} ${count === 1 ? 'agent' : 'agents'}`,
    waiting: (count: number, shown: string) => `${shown} ${count === 1 ? 'conversation is' : 'conversations are'} waiting for a reply`,
    noMatch: 'No agent matches.',
    query: (words: string) => `“${words}”`,
    removeQuery: (words: string) => `Remove the search ${words}`,
    removeTeam: (label: string) => `Remove the team filter ${label}`,
  },
  last: (kind: 'message' | 'reply', when: string) => (kind === 'message' ? `You wrote ${when}` : `It replied ${when}`),
  noConversation: 'Nothing written yet',
  states: { working: 'Working', idle: 'Idle', away: 'Not running' },
  back: 'All agents',
  conversationWith: (label: string) => `Conversation with ${label}`,
  team: (label: string) => `Team ${label}`,
  reading: 'Reading the conversation…',
  nothingWritten: 'Nothing has been written yet.',
  awayTitle: (label: string) => `${label} is not running`,
  away: 'A message waits until it starts. After an hour it expires, and is not delivered later.',
  waitingFor: (label: string) => `Waiting for a reply from ${label}`,
  earlier: (count: string) => `Show the ${count} earlier entries`,
  toFirst: 'Go to the first entry',
  seeInOrg: 'See in the org',
  youWrote: 'You',
  replyFrom: (label: string) => label,
  held: 'This reply was held, because it looked as if it held a secret. Its words are not shown.',
  message: {
    queued: (label: string) => `Waiting for ${label}`,
    queuedAway: (label: string) => `Waiting for ${label}. It expires if an hour passes before it starts.`,
    expired: 'Not delivered: it expired',
    refused: (reason: string) => `Not delivered: ${reason}`,
    refusedNoReason: 'Not delivered: it was refused',
    unknown: 'Where it is is not known',
  },
  noReplyYet: 'No reply yet',
  composer: {
    field: (label: string) => `Message to ${label}`,
    placeholder: (label: string) => `Write what you want ${label} to know or do.`,
    sendWith: (key: string) => `Send (${key} Enter)`,
    count: (used: string, most: string) => `${used} / ${most}`,
    tooLong: (most: string) => `A message is at most ${most} characters.`,
    hidden: 'This message holds a character that cannot be sent: a control character or one that hides or reorders text.',
    notSent: (reason: string) => `Not sent: ${reason}`,
    sending: 'Signing…',
    custodyFile: 'This device keeps its key in a file. A team takes messages only from the devices it trusts, usually one whose key is in hardware, and if it does not take this one, what you send is shown as not delivered.',
    custodyBrowser: 'This browser keeps its key in its profile. A team takes messages only from the devices it trusts, usually one whose key is in hardware, and if it does not take this one, what you send is shown as not delivered.',
    custodyOff: 'Messages to this team are off: its setting names no key it takes. What you send is shown as not delivered.',
    custodyTakes: (taken: readonly string[], own: string) => `This team takes messages only from a key kept in ${taken.join(' or ')}. This device’s key is kept in ${own}, so what you send is shown as not delivered.`,
    custodyNames: { hardware: 'hardware', browser: 'a browser profile', file: 'a file' },
    cannotAdd: 'Add this device to write to an agent. What you wrote is kept.',
    cannotUnsupported: 'This browser cannot make the key that signs messages. Open the page in a current Chrome, Safari, or Firefox, over HTTPS. What you wrote is kept.',
    messageTo: (label: string) => `Message to ${label}`,
  },
  // What voice says under no field: the settings row chooses it (settingsScreen.voice), and a problem is told as a notice.
  voice: {
    // The microphone's name while voice is off: pressing it opens the setting, and says so.
    offTitle: 'Voice input is off. This opens its settings.',
    problems: {
      blocked: 'The microphone is blocked for this site. Allow it in the browser’s settings to speak. You can keep typing.',
      network: 'The browser’s recognition needs the network, and it did not answer. You can keep typing.',
      noMicrophone: 'No microphone was found. You can keep typing.',
      language: 'This browser cannot recognize this language here. Pick the other one, or keep typing.',
      failed: 'Voice input stopped. You can keep typing.',
    },
  },
  keptState: {
    sending: 'Sending…',
    retrying: (retry: string | null) => `Not sent yet. ${retry === null ? 'Trying again now.' : `Next try ${retry}.`}`,
    failed: (reason: string) => `Not sent: ${reason}`,
  },
  notFound: 'There is no conversation with this agent. Its team may not offer it any more.',
  readFailed: 'The conversation could not be read just now. What is shown is what was read last.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    talk: typeof talk
  }
}
