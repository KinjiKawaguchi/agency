export const requestText = {
  box: {
    replyLabel: 'Reply (you may write without choosing)',
    decideWith: (option: string) => `Decide with “${option}”`,
    replyWith: (option: string) => `Reply with “${option}”`,
    noteWithDecision: 'Comment (optional), sent with the decision',
    /** Under what is written, while there is any: words reach the team's agents, so the team's node takes them only from a browser or app it lets write to its agents (agency#3526). */
    wordsCustody: 'Words reach the team’s agents, so the team takes them only from a browser or app it lets write to its agents. A choice alone is taken from any of yours.',
    reduceBy: (over: string) => `Remove ${over} ${over === '1' ? 'character' : 'characters'}`,
    characterLimit: (most: string) => `You can send at most ${most} characters.`,
    draftNotStored: 'The draft could not be kept',
    draftStorageUnavailable: 'Browser storage is unavailable. If you close this tab, what you wrote is lost.',
    keys: (key: string) => `Choose an option with a number key, and send with ${key} + Enter.`,
    /** A button's title: what it does, and the keys that do it from the box of words. */
    withSendKey: (action: string, key: string) => `${action} (${key} Enter)`,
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
    pageUnavailable: 'The page could not be displayed',
    pageFilesMissing: 'The required files could not be loaded.',
    pageReadText: 'Read as text',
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
    changedBeforeDecision: 'The contents differ from what you read. Read them again to be able to decide.',
    changedTitle: 'The content changed',
    changedRead: 'I have read it',
  },
}

declare module '../words' {
  interface EnglishWords {
    requestText: typeof requestText
  }
}
