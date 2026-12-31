// Part of the first script, through the app's frame: nothing here draws, or brings words or a stylesheet.
export { keptAnswerRecovery, loggedAnswerRecovery, type AnswerRecovery } from './model/answerRefusal'
export { isMessageIn, MESSAGE_ANCHOR, messageKey, priorityKey, ticketKey, type KeptDecision, type KeptMessage, type OutboxEntry } from './model/entry'
export { keptKey } from './model/hiddenKeys'
export { behaviorOf } from './model/kinds'
export { nextTryIn } from './model/nextTry'
export { OutboxProvider, useOutbox, type Outbox } from './model/OutboxProvider'
export { isWaitingForSignIn, pauseSaid, type PauseSaid } from './model/signInPause'
export { loadOutbox, OUTBOX_STORAGE_KEY, saveOutbox } from './model/storage'
