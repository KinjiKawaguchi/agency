// The decision desk.
import type { Around } from './around'
import { inbox } from './inbox'
import { rootChanges } from './rootChanges'

export const desk = {
  rootChanges,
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
  inbox,
  pile: {
    // The web no longer narrows the desk to one team; the Apple app's desk still does, and ties its words to these (SharedWordsTieTests).
    scope: {
      only: (label: string) => `Showing only ${label}.`,
      unheld: (team: string) => `You do not have the team “${team}”. Every team is shown.`,
      all: 'Show all teams',
    },
    answerFor: (label: string) => `Answer for ${label}`,
    showMore: (count: number) => `Show ${count} more`,
  },
  tray: {
    title: 'Sending decisions',
    titleMessages: 'Sending messages',
    titleBoth: 'Sending decisions and messages',
    sending: 'Sending…',
    // `retry` is when the next try is, as the log words it ("in under a minute", "in 4 minutes"), and null when it is now.
    retrying: (retry: string | null) => `Not sent yet. ${retry === null ? 'Trying again now.' : `Next try ${retry}.`}`,
    sendAgain: 'Send again',
    sendAgainFor: (title: string) => `Send again: ${title}`,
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
    unavailable: (reason: string) => `Recent decisions could not be loaded: ${reason}`,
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
