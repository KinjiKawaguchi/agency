// The decision desk.
import type { Around } from './around'
import { inbox } from './inbox'

export const desk = {
  rootChanges: {
    label: 'Changes waiting for the root key',
    title: (count: number) => (count === 1 ? '1 change waits for the root key’s signature.' : `${count} changes wait for the root key’s signature.`),
    item: (what: string, org: string, when: string) => `${what} (${org}, asked ${when})`,
    unknownChange: 'A change this page cannot describe',
    addMember: (label: string, member: string) => `Add member ${label} (${member})`,
    addDevice: (label: string, member: string) => `Add device ${label} for ${member}`,
    removeDevice: (device: string, member: string) => `Remove device ${device} of ${member}`,
    command: ['Sign them together on the root key’s node: run ', ' there.'] satisfies Around,
  },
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
    failed: (reason: string) => `Not sent: ${reason}`,
    sendAgain: 'Send again',
    sendAgainFor: (title: string) => `Send again: ${title}`,
    discard: 'Discard',
    discardFor: (title: string) => `Discard: ${title}`,
    discardNote: 'Discarding gives the request back to the pile with what you wrote.',
    discardMessageNote: 'Discarding gives the message back to its conversation to write again.',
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
    sendFailed: (reason: string) => `Could not send: ${reason}`,
    cannotSign: {
      prompt: 'Add this device to decide or comment. What you wrote is kept.',
      add: 'Add this device',
      unsupported: 'This browser cannot make the key that signs decisions. Open the page in a current Chrome, Safari, or Firefox, over HTTPS. What you wrote is kept.',
    },
    refused: (reason: string) => `The team’s node refused the decision: ${reason}`,
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    desk: typeof desk
  }
}
