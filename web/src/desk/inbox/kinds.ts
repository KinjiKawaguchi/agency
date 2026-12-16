
/**
 * What the inbox sorts its entries by, in the owner's words: a request waits for the viewer's answer, or a change needs a signature. Every request is the first,
 * whatever its kind (a proposal, a question, a pending decision): the owner (2026-12-17) does not tell a question and a decision apart, since both wait for the
 * member's answer in the same way. A change that waits for the root key's signature is the second, and is no request.
 */
export type ListKind = 'request' | 'sign'

/** The kinds in the order the inbox lists them. */
export const LIST_KINDS: readonly ListKind[] = ['request', 'sign']

/**
 * Whether an open request names its kind above its title. The owner has not settled the labels, so this is the one place that turns them on or off.
 */
export const SHOW_KIND_ON_ITEM = true
