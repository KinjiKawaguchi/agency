import type { RefusalCode } from '../api/clientApi'

/**
 * The codes of the protocol's list (docs/protocol.md, "Refusals") that a client says in its own words: all but `invalid` and `conflict`, which are the codes of a 400 and a 409 that have no
 * reason of their own, so that the node's sentence is the only reason there is and is quoted, and the three of a 403 or a 404. Those say only that sending a message again changes nothing; the chat reads them itself, and
 * a failed write says a 403 and a 404 by the status.
 */
export type KnownRefusalCode = Exclude<RefusalCode, 'invalid' | 'conflict' | 'messageNotAllowed' | 'agentGone' | 'teamGone'>

/**
 * The sentence of the catalog for a code, or none for the codes left out of `KnownRefusalCode`, for a code a newer node gives, and for none given. The catalog is a record of every `KnownRefusalCode`, so that a code added to the
 * list is a type error until it has a sentence, and the codes it holds are the codes this client knows.
 */
export const refusalSentence = (sentences: Readonly<Record<KnownRefusalCode, string>>, given: string | undefined): string | undefined =>
  given !== undefined && Object.hasOwn(sentences, given) ? sentences[given as KnownRefusalCode] : undefined

/** Whether the refusal says that nobody can know whether the decision took effect: the place that says it was not accepted, or not sent, must then not say so. */
export const isOutcomeUnknown = (given: string | undefined): boolean => given === 'envelopeCutShort'
