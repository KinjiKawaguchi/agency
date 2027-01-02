import type { HistoryEntry } from '@/api/clientApi'
import { signerOf } from './signer'

/**
 * The names of the members by their id, as the history itself gives them, the newest last. Only of versions whose signature is right: whoever wrote another could give one member the name of
 * somebody else.
 */
export function namesIn(entries: readonly HistoryEntry[]): ReadonlyMap<string, string> {
  return new Map(
    entries.flatMap((entry) => {
      const signer = signerOf(entry)
      if (signer === undefined) return []
      const signed = entry.signer?.member === undefined || signer.key === 'agent' ? [] : [[entry.signer.member, entry.signer.name] as const]
      const changed = (entry.changeDetails ?? [] /* stand-in-ok(optional): an older node gives no fields, in an answer that has come */).filter(({ about }) => about === 'member').map(({ id, name }) => [id, name] as const)
      return [...signed, ...changed].flatMap(([id, name]) => (id === undefined || name === undefined || name === '' ? [] : [[id, name] as const]))
    }),
  )
}
