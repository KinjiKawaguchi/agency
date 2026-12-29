// The inbox: the one list of what waits for the viewer, and the request that is open. Its words are the owner's table (docs/glossary.md, "Requests and decisions").
// The Apple apps' strings follow this file and `ja/inbox.ts`.
export const inbox = {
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
  others: 'Waiting for another member’s reply',
  filters: {
    places: 'Organizations and teams (any number)',
    withCount: (word: string, count: number) => `${word} (${count})`,
    orgAll: (org: string) => `${org} (all)`,
    froms: 'Raised by',
    sort: 'Order',
    sortRecent: 'Newest post first',
    sortWaiting: 'Most participants waiting first',
    /** The button of the order, while it is not the usual one. */
    withChoice: (word: string, choice: string) => `${word}: ${choice}`,
    /** The tree of the filter: the orgs, their teams, and whoever raised a request. */
    tree: 'Teams and authors',
    withOthers: 'Also show what waits for another member',
    seek: 'Search by name or team',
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
  /**
   * The mark of a request raised with an agent key (`Request.via`, as the team's node says): the same in the list and on the open request, a key and the words, never the key or a
   * colour alone. A value the screen does not know is marked as `agent-key`; a request with no `via` has no mark. The title is the mark's hover word, and the open request also shows it as a line.
   */
  via: {
    agentKey: 'Agent key',
    revokedAgentKey: 'Agent key (revoked)',
    agentKeyTitle: 'Raised by an agent with its own key, from another machine than the node.',
    revokedAgentKeyTitle: 'Raised with an agent key that has been revoked since. The request is still open.',
  },
  /** What a screen reader is told while the teams are read. */
  loading: 'Reading the requests.',
  empty: { title: 'No requests', text: 'New ones from your teams appear here.', line: 'No request needs your reply.' },
  noMatch: { title: 'No request matches', text: 'Change the words or the filters, or remove them.', clear: 'Remove all conditions' },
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
  decided: {
    title: 'Handled',
    commentOnly: 'Only a comment',
    failed: 'Could not be sent',
    resend: 'Send again',
    resendFor: (title: string) => `Send again: ${title}`,
    discard: 'Discard',
    discardFor: (title: string) => `Discard: ${title}`,
    retryingAt: (when: string) => `Not sent yet. Next try ${when}.`,
    retryingNow: 'Not sent yet. Trying again now.',
    refusedLead: 'The node refused the decision.',
    discardNote: 'Discarding it puts the request back in the list, with what you wrote.',
    discardWordsNote: 'Discarding it gives back what you wrote.',
    /** A decision signed more than seven days ago: the receiver refuses it after that, so it is not sent (`outbox/expiry.ts`). */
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
}
