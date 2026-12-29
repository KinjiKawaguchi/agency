// The decision desk.
import type { Around } from './around'

export const desk = {
  /** Under a field whose draft could not be stored in the tab (a request's comment, a message to an agent). */
  draftNotKept: 'This draft is not kept in this browser. If you close this tab, what you wrote is lost.',
  /** Under an empty field when the draft kept in the tab could not be read: it is left as it is until the person writes. */
  draftUnreadable: 'The draft kept in this browser could not be read. Writing a new one replaces it.',
  recovery: {
    label: 'Recovery of an org',
    started: (org: string) => `A recovery of ${org} was started.`,
    startedTakingEffect: (org: string, time: string) => `A recovery of ${org} was started. It takes effect at ${time}.`,
    ifNotYou: 'If this wasn’t you, cancel it on the root key’s node:',
    cancelByName: ['If this wasn’t you, cancel it on the root key’s node by running ', ' for this org.'] satisfies Around,
    underway: (org: string) => `${org}’s root key is being recovered.`,
    underwayTakingEffect: (org: string, time: string) => `${org}’s root key is being recovered; it takes effect at ${time}.`,
    ownerCanCancel: 'Its owner can cancel it.',
    newRootKey: (fingerprint: string) => `New root key: ${fingerprint}`,
    replacesRecoveryKey: 'It also replaces the recovery key.',
  },
  // Shared by the skeleton, the talk counter and the confirmation preview.
  inbox: {
    title: 'Inbox',
    search: 'Search requests',
    /** What the search field itself says it looks in. */
    searchHint: 'Requests, names, teams',
    filter: 'Filter',
    kindsLabel: 'Kind',
    /** What the list is sorted into. Every request (a proposal, a question, a pending decision, a kind this client does not know) is "Needs a reply". */
    kinds: { all: 'All', request: 'Needs a reply', sign: 'Needs a signature' },
    /** The same two kinds as the buttons over the list name them, short. */
    chips: { request: 'Reply', sign: 'Sign' },
    card: {
      from: (name: string) => `From ${name}`,
      waiting: (count: number) => (count === 1 ? '1 participant is waiting' : `${count} participants are waiting`),
      posts: (count: number) => (count === 1 ? '1 post' : `${count} posts`),
      newReplies: (count: number) => (count === 1 ? '1 new reply' : `${count} new replies`),
      hit: (who: string) => `${who}: `,
      hitFirst: 'First explanation: ',
      hitDocument: 'Document: ',
      hitOption: 'Option: ',
      signOnRoot: 'Signed on the root key’s node',
      waits: (count: number) => (count === 1 ? '1 participant waits' : `${count} participants wait`),
      waitsStop: (count: number) => (count === 1 ? 'The work of 1 participant is stopped until you decide' : `The work of ${count} participants is stopped until you decide`),
      waitsFor: (who: string) => `Waiting for ${who}`,
      standIn: (label: string) => `Answer for ${label}`,
      othersLine: (who: string) => `Waiting for ${who}’s reply. You can read it, but not answer it.`,
      othersLineUnnamed: 'Waiting for another member’s reply. You can read it, but not answer it.',
    },
    /** What a screen reader is told while the teams are read. */
    loading: 'Reading the requests.',
    box: {
      options: 'Options',
      recommended: 'The author’s recommendation',
      replyLabel: 'Reply (you may write without choosing)',
      commentLabel: (from: string) => `Comment (optional). A question goes here too. Sent without a decision, it reaches ${from} and waits for a reply. Written with a decision, it is a note.`,
      decide: 'Decide',
      reply: 'Reply',
      decideWith: (option: string) => `Decide with “${option}”`,
      replyWith: (option: string) => `Reply with “${option}”`,
      comment: 'Send a comment',
      needOption: 'To decide, choose an option.',
      noteWithDecision: 'Comment (optional), sent with the decision',
      /** Under what is written, while there is any: words reach the team's agents, so the team's node takes them only from a browser or app it lets write to its agents (agency#3526). */
      wordsCustody: 'Words reach the team’s agents, so the team takes them only from a browser or app it lets write to its agents. A choice alone is taken from any of yours.',
      overLimit: (most: string, over: string) => `A comment is at most ${most} characters. It is over by ${over}.`,
      keys: (key: string) => `Choose an option with a number key, and send with ${key} + Enter.`,
      /** A button's title: what it does, and the keys that do it from the box of words. */
      withSendKey: (action: string, key: string) => `${action} (${key} Enter)`,
    },
    bar: {
      label: 'Decide or comment',
      decideOrComment: 'Decide or comment',
      comment: 'Comment',
      sheet: 'Decide',
      close: 'Close',
    },
    sidebar: {
      hide: 'Hide the list',
      show: 'Show the list',
    },
    confirm: {
      label: 'Confirm sending',
      title: 'Send this?',
      commentOnly: 'Only a comment is sent.',
      chose: (choice: string) => `You chose “${choice}”.`,
      note: (text: string) => `Note: ${text}`,
      hint: 'It is signed in this browser, then sent to the team’s node. It cannot be taken back once signed. This is asked every time you decide, until you choose below not to be asked again.',
      skip: 'Do not ask again (you can turn it back on in the settings)',
      send: 'Sign and send',
      cancel: 'Cancel',
    },
    /** The setting that says whether a confirmation comes before deciding, as the Android app says it (`android/tools/settings-words.mjs`). The web's own words are in `settingsLook.confirm`. */
    settings: {
      title: 'Confirm before deciding',
      on: 'Ask',
      off: 'Do not ask',
      label: 'Ask for a confirmation before deciding',
      onNote: 'Pressing Decide shows a confirmation.',
      offNote: 'Pressing Decide signs and sends at once, except after you have read a changed explanation: then the confirmation is asked anyway.',
      hint: 'It cannot be taken back once signed. Choosing “Do not ask again (you can turn it back on in the settings)” in the confirmation turns this off.',
    },
    thread: {
      /** The place of a request's page a post is about, above its words. */
      aboutPlace: (heading: string) => `About “${heading}”`,
      label: 'The explanation and the replies, newest first',
      you: 'You',
      writing: 'Writing a reply…',
      jumpToFirst: 'To the first explanation ↓',
      showOlder: (count: number) => `Show ${count} older`,
      foldOlder: 'Fold the older posts',
      chose: (choice: string) => `chose “${choice}”`,
      readDocument: (characters: string) => `Read the document (about ${characters} characters)`,
    },
    explanation: {
      background: 'Background',
      about: 'What it is about',
      whyNow: 'Why now',
      ifNobodyDecides: 'If nobody decides',
      terms: 'Words',
      caution: (author: string) => `${author}’s caution`,
      mock: (author: string) => `${author}’s mock`,
      mockDrawing: 'Drawing the mock…',
      mockNotDrawn: 'The mock could not be drawn here. What it shows:',
      page: (author: string) => `${author}’s page`,
      /** The band over a request's page: the page is the author's, and not a screen of the app. */
      pageNotApp: 'Not the app’s screen',
      pageDrawing: 'Drawing the page…',
      pageNotDrawn: 'The page could not be drawn here. What it says:',
      pageEnded: 'The page stopped answering and was closed. What it says:',
      pageMoved: 'The page tried to move its frame and was closed. What it says:',
      pageSlow: 'The page did not finish drawing in time and was closed. What it says:',
      pageLoadAgain: 'Load it again',
      pageLoadAgainIn: (seconds: number) => `You can load it again in ${seconds} s`,
      source: 'Source',
      recommended: 'The author’s pick',
      effectBetter: 'The author sees this as better.',
      effectWorse: 'The author sees this as worse.',
      deltaTo: 'to',
      done: '(done)',
      todo: '(to do)',
      changed: 'The explanation was rewritten. Read it again before you decide.',
      changedRead: 'I have read it',
    },
  },
  pile: {
    answerFor: (label: string) => `Answer for ${label}`,
    showMore: (count: number) => `Show ${count} more`,
  },
  tray: {
    title: 'Sending decisions',
    /** No screen of the web says this one: it is here for the iPhone app, whose word is held to it (SharedWordsTieTests.swift). */
    titleMessages: 'Sending messages',
    sending: 'Sending…',
    // `retry` is when the next try is, as the log words it ("in under a minute", "in 4 minutes"), and null when it is now.
    retrying: (retry: string | null) => `Not sent yet. ${retry === null ? 'Trying again now.' : `Next try ${retry}.`}`,
    sendAgain: 'Send again',
    discard: 'Discard',
    unreachable: 'Not sent. The home node cannot be reached.',
    discardFor: (title: string) => `Discard: ${title}`,
    notSent: 'Not sent',
    more: (count: number) => `+${count} more`,
    // What the team's node said when it refused a priority, in words of this page.
    priorityRefusals: {
      harness: 'The team’s harness cannot take priorities yet.',
      owner: 'Only the owner of the team sets a priority.',
      newer: 'A newer decision for this task was already applied.',
    },
    // The words of the node's refusal of a new ticket.
    ticketRefusals: {
      harness: 'This team’s board does not take tasks from here.',
      owner: 'Only this team’s owner can make a task here.',
    },
  },
  recent: {
    chose: (choice: string) => `Chose “${choice}”.`,
    answeredFor: (label: string) => `Answered for ${label}.`,
    underMinute: 'in under a minute',
    // Read by the Android and Apple apps, whose desk words come from this catalog; the web screen says a refusal with the shared write-failure words instead.
    refusedDetail: (reason: string) => `The team’s node refused it: ${reason}`,
    // A decision that sets a ticket's priority: it answers no request, so the log says what was set.
    priorityNames: { highest: 'Highest', high: 'High', medium: 'Medium', low: 'Low', deferred: 'Deferred' },
    prioritySet: (task: string, priority: string) => `Set the priority of ${task} to ${priority}.`,
    priorityCleared: (task: string) => `Cleared the priority of ${task}.`,
    // A decision that makes a task: it answers no request, so the log says what was asked for.
    newTicket: 'A new task.',
    newTicketWith: (priority: string) => `A new task, priority ${priority}.`,
    unavailable: (reason: string) => `What was handled could not be loaded: ${reason}`,
  },
  paper: {
    noteLabelOpen: 'Your answer',
    needAnswer: 'Pick an option or write an answer first.',
    needDecision: 'Write your decision first.',
    sendFailed: 'Could not send.',
    refused: (reason: string) => `The team’s node refused the decision: ${reason}`,
    cannotSign: {
      prompt: 'Add this device to decide or comment. What you wrote is kept.',
      promptIn: (org: string) => `This device is not added in ${org}, or was removed from it. Add it there to decide or comment. What you wrote is kept.`,
      asked: (org: string) => `This device asked to be added in ${org}. A device of that org has to approve it before you can decide or comment there. What you wrote is kept.`,
      askedHow: 'How it gets approved',
      add: 'Add this device',
      unsupported: 'This browser cannot make the key that signs decisions. Open the page in a current Chrome, Safari, or Firefox, over HTTPS. What you wrote is kept.',
    },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    desk: typeof desk
  }
}
