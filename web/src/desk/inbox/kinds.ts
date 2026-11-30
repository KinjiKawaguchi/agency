import type { RequestKind } from '../../api/teamview'

/**
 * What the inbox sorts its entries by, in the owner's words: a decision is needed, a question is asked, or a signature is needed. A request is one of the first two by
 * its kind; a change that waits for the root key's signature is the third, and is no request.
 */
export type ListKind = 'decision' | 'question' | 'sign'

/** The kinds in the order the inbox lists them. */
export const LIST_KINDS: readonly ListKind[] = ['decision', 'question', 'sign']

/**
 * Which group of the inbox each kind of request is in: the one place that says it, and the same grouping as on the iPhone (`InboxKindGroups`). The owner has not
 * settled whether a question and a decision are told apart, so changing it here changes the lists, the kind chips and the headings together. A kind that this
 * client does not know is a decision.
 */
export const InboxKindGroups: Readonly<Record<RequestKind, Exclude<ListKind, 'sign'>>> = {
  proposal: 'decision',
  pendingDecision: 'decision',
  question: 'question',
}

/** The group of a request's kind; a kind that a newer node sends and this client does not know is asked to be decided, as the iPhone does. */
export const listKindOf = (kind: RequestKind): Exclude<ListKind, 'sign'> => (Object.hasOwn(InboxKindGroups, kind) ? InboxKindGroups[kind] : 'decision')

/**
 * Whether an open request names its kind (needs a decision, a question) above its title. The owner has not settled the labels, so this is the one place that
 * turns them on or off.
 */
export const SHOW_KIND_ON_ITEM = true
