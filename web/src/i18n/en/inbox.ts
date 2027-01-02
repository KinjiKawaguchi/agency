// The inbox: the one list of what waits for the viewer, and the request that is open. Its words are the owner's table (docs/glossary.md, "Requests and decisions").
// Native readers and the open inbox use the same catalog, including the labels shared with other screens in desk.ts.
import { nativeInbox } from './nativeInbox.ts'
import { requestText } from './requestText.ts'
import { desk } from './desk.ts'

const inboxDetails = {
  yesterday: 'Yesterday',
  others: 'Waiting for another member’s reply',
  failedReply: 'Could not be sent',
  newReply: 'New reply',
  filters: {
    places: 'Organizations and teams (any number)',
    withCount: (word: string, count: number) => `${word} (${count})`,
    orgAll: (org: string) => `${org} (all)`,
    froms: 'Raised by',
    sort: 'Order',
    sortRecent: 'Newest post first',
    sortNewest: 'Newest first',
    sortOldest: 'Oldest first',
    sortWaiting: 'Most participants waiting first',
    /** The button of the order, while it is not the usual one. */
    withChoice: (word: string, choice: string) => `${word}: ${choice}`,
    /** The tree of the filter: the orgs, their teams, and whoever raised a request. */
    tree: 'Teams and authors',
    withOthers: 'Also show what waits for another member',
    seek: 'Name or team',
    nothingFound: 'Nothing found',
    /** The files of the search, or of what a menu shows, did not come. */
    notLoaded: 'This part could not be loaded.',
  },
  applied: {
    label: 'Conditions applied',
    query: (words: string) => `“${words}”`,
    drop: (what: string) => `Remove ${what}`,
    clear: 'Remove all',
    results: (shown: number, all: number) => `${shown} of ${all} requests match.`,
    none: 'No request matches.',
    // Said when some team could not be read, so that the whole is not known.
    matching: (shown: number) => (shown === 1 ? '1 request matches.' : `${shown} requests match.`),
  },
  /**
   * The mark of a request raised with an agent key (`Request.via`, as the team's node says): the same in the list and on the open request, a key and the words, never the key or a
   * colour alone. A value the screen does not know is marked as `agent-key`; a request with no `via` has no mark. The title is the mark's hover word, and the open request also shows it as a line.
   */
  via: {
    agentKey: 'Agent key',
    revokedAgentKey: 'Agent key (revoked)',
    agentKeyTitle: 'Raised by an agent with its own key, from another machine than the node.',
    revokedAgentKeyTitle: 'Raised with an agent key that has been revoked since. The request is still open.',
    senderUnverified: 'The sender could not be verified',
    checkBeforeDeciding: 'Check with the team before deciding.',
  },
  empty: { title: 'No requests', text: 'New ones from your teams appear here.', line: 'No request needs your reply.' },
  noMatch: { title: 'No request matches', line: 'No request matches', text: 'Change the words or the filters, or remove them.', clear: 'Remove all conditions' },
  failed: {
    title: 'Requests could not be read',
    retry: 'Read again',
    /** The node does not answer: no connection, or no answer in time. */
    unreachable: 'The node cannot be reached. Try again in a moment.',
    /** The node answered and did not give the requests (401, 403, another 4xx). It says only what happened; reading again is by hand. */
    refused: 'The node did not give the requests.',
    /** Any other failed answer: one that cannot be read or is too large, a redirect, a 5xx. */
    other: 'The node could not give the requests just now. Try again in a moment.',
  },
  detail: {
    gone: 'This request is not in the inbox',
    goneWhy: 'It may have been decided elsewhere, withdrawn, or no longer be waiting for you.',
    notFound: 'This request was not found',
    backToList: 'Back to the Inbox',
    back: 'Inbox',
    from: (name: string, when: string) => `From ${name} · ${when}`,
    blocked: (count: number) => (count === 1 ? '1 participant cannot go on until this is decided' : `${count} participants cannot go on until this is decided`),
    onlyThisTeam: 'Show only this team’s requests',
    nothingOpen: 'Open a request from the list.',
    /** A request a notification or a link names that the list does not hold, once every team has been read: it was decided, or it no longer waits for the viewer. */
    missing: 'This request is not in the inbox. It was decided, or it no longer waits for your answer.',
    /** The same, when some team could not be read, so the request may be in it. */
    missingUnread: 'This request was not found. It may be in a team that could not be read.',
    signHere: 'To sign them together, run this on the root key’s node:',
    copy: 'Copy',
    copied: 'Copied.',
  },
  decided: {
    title: 'Handled',
    commentOnly: 'Only a comment',
    failed: 'Could not be sent',
    unknown: 'Not known if it took effect',
    resend: 'Send again',
    resendFor: (title: string) => `Send again: ${title}`,
    discard: 'Discard',
    discardFor: (title: string) => `Discard: ${title}`,
    retryingAt: (when: string) => `Not sent yet. Next try ${when}.`,
    retryingNow: 'Not sent yet. Trying again now.',
    refusedLead: 'The node refused the decision.',
    discardNote: 'Discarding it puts the request back in the list, with what you wrote.',
    discardWordsNote: 'Discarding it gives back what you wrote.',
    /** A decision signed more than seven days ago: the receiver refuses it after that, so it is not sent (`entities/outbox/model/expiry.ts`). */
    expired: 'This decision was signed more than seven days ago. Discard it and decide again.',
    /** The result of sending could not be confirmed. Only the Android app draws it: such a decision may have reached the team, so it is not sent again by itself, and the web never draws this. The Android app's generated copy is tied to it by a test (`unconfirmedWords.test.ts`). */
    unconfirmed: 'The result of sending could not be confirmed. It may have reached the team. If it did, deciding again is refused.',
    /** Sending is paused until the person signs in again; said once for the decisions that wait together. */
    signInEnded: 'Your sign-in expired. Sign in again and this decision is sent.',
    /** A recent decision opened: the request it answered, read only, as it was when it was decided. */
    tag: 'Decided',
    decidedAt: (when: string) => `Decided ${when}`,
    chosen: 'Your choice',
    yourNote: 'Your note',
    yourComment: 'Your comment',
    /** The node did not keep the request: a decision made before it kept them, or one for a team it had not read. */
    noRequest: 'The node did not keep this request, so only what you decided is shown.',
    unreadable: (reason: string) => `This decision could not be loaded: ${reason}`,
    missing: 'This decision is not in the log any more: the node keeps the last 500.',
  },
}

export const inboxPage = { ...desk.inbox, ...inboxDetails }

// The native apps take the full catalog, including the words used inside a request.
function nativeWords() {
  return {
    ...inboxPage,
    ...requestText,
    ...nativeInbox,
    confirm: { ...desk.inbox.confirm, ...nativeInbox.confirm },
    thread: { ...desk.inbox.thread, ...nativeInbox.thread },
    box: { ...desk.inbox.box, ...requestText.box, ...nativeInbox.box },
  }
}

export const inbox = /* @__PURE__ */ nativeWords()

declare module '../words' {
  interface EnglishWords {
    inboxPage: typeof inboxPage
  }
}
