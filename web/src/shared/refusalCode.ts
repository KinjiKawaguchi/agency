import type { RefusalCode } from '../api/clientApi'

/**
 * The codes of the protocol's list (docs/protocol.md, "Refusals") that a client says in its own words: all but `invalid` and `conflict`, which are the codes of a 400 and a 409 that have no
 * reason of their own, so that the node's sentence is the only reason there is and is quoted.
 */
export type KnownRefusalCode = Exclude<RefusalCode, 'invalid' | 'conflict'>

/**
 * The sentence of the catalog for a code, or none for `invalid` and `conflict`, for a code a newer node gives, and for none given. The catalog is a record of every `KnownRefusalCode`, so that a code added to the
 * list is a type error until it has a sentence, and the codes it holds are the codes this client knows.
 */
export const refusalSentence = (sentences: Readonly<Record<KnownRefusalCode, string>>, given: string | undefined): string | undefined =>
  given !== undefined && Object.hasOwn(sentences, given) ? sentences[given as KnownRefusalCode] : undefined
