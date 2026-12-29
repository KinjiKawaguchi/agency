import type { HistoryEntry, SignerKey } from '@/api/clientApi'

/** Who signed an entry, as the node says it. */
export interface Signer {
  /** Whose key it was. */
  key: SignerKey
  /** The person or the agent who holds the key, where the node names one: a recovery key has no holder that it knows of. */
  name: string | undefined
  /** The node's line on the key, with its fingerprint. */
  said: string
}

const firstSaid = (...texts: readonly (string | undefined)[]): string | undefined => texts.find((text) => text !== undefined && text !== '')

/** Who signed, only where the node found the signature valid: of any other it is not known who made the change. */
export function signerOf(entry: HistoryEntry): Signer | undefined {
  if (entry.signature !== 'valid' || entry.signedBy === undefined) return undefined
  const { signer, signedBy: said } = entry
  // Without the fields, an entry that names an agent or a unit was signed with their key, and any other with the root's or the recovery key.
  if (signer === undefined) return { key: entry.agent !== undefined ? 'agent' : entry.unit !== undefined ? 'unit' : 'root', name: undefined, said }
  return { key: signer.key, name: firstSaid(signer.name, signer.member, signer.key === 'agent' ? entry.agent : undefined), said }
}
