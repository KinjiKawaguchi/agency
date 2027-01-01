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
    /** More than one of them, in one line over the list of the orgs. */
    startedMany: (count: string) => `Recoveries of ${count} orgs were started.`,
    /** Under that line: from when the one that is the first to be over can be finished. */
    firstCanFinishFrom: (time: string) => `The first can be finished from ${time}.`,
    /** At the end of the row of an org whose root key this node holds, which unfolds to the command. */
    howToCancel: 'How to cancel it',
    canFinishFrom: (time: string) => `The recovery can be finished from ${time}.`,
    ifNotYou: 'If this wasn’t you, cancel it on the root key’s node:',
    cancelByName: ['If this wasn’t you, cancel it on the root key’s node by running ', ' for this org.'] satisfies Around,
    underway: (org: string) => `${org}’s root key is being recovered.`,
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
      decide: 'Decide',
      reply: 'Reply',
      comment: 'Send a comment',
    },
    bar: {
      label: 'Decide or comment',
      decideOrComment: 'Decide or comment',
      comment: 'Comment',
      sheet: 'Decide',
      close: 'Close',
    },
    confirm: {
      label: 'Confirm sending',
      title: 'Send this?',
      chose: (choice: string) => `You chose “${choice}”.`,
      skip: 'Do not ask again (you can turn it back on in the settings)',
      send: 'Sign and send',
      cancel: 'Cancel',
    },
    thread: {
      /** The place of a request's page a post is about, above its words. */
      aboutPlace: (heading: string) => `About “${heading}”`,
      you: 'You',
      showOlder: (count: number) => `Show ${count} older`,
      foldOlder: 'Fold the older posts',
      chose: (choice: string) => `chose “${choice}”`,
      readDocument: (characters: string) => `Read the document (about ${characters} characters)`,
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
    answerCheck: {
      changed: 'The request has changed. Read it again before sending.',
      gone: 'The request no longer waits for you.',
    },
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
