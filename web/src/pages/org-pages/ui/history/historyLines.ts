import type { ChangeKind, HistoryChange, HistoryEntry, SignerKey } from '@/api/clientApi'
import { contains } from '../find/pageSearch'

/** Changes this node does not keep, one after the other: `first` and `last` are the same for one alone. */
export interface Gap {
  first: number
  last: number
}
export type HistoryLine = { entry: HistoryEntry } | { gap: Gap }

/** The lines of one day, newest first. A line whose time is not known stands with the day over it, and has none where it is the first. */
export interface HistoryDay {
  /** A moment of the day, as the node gave it. */
  at: string | undefined
  lines: readonly HistoryLine[]
}

/** Who signed an entry, as the node says it. */
export interface Signer {
  /** Whose key it was. */
  key: SignerKey
  /** The person or the agent who holds the key, where the node names one: a recovery key has no holder that it knows of. */
  name: string | undefined
  /** The node's line on the key, with its fingerprint. */
  said: string
}

/** A change of an entry: the node's sentence, and the same in fields where the node gives them. */
export interface ChangeLine {
  said: string
  fields: HistoryChange | undefined
}

export type KindFilter = ChangeKind | 'all'

/** What the viewer looks for. */
export interface Looked {
  words: string
  kind: KindFilter
}

/** What the page itself says of an entry, in the viewer's language, which can be looked for too. */
export interface OwnWords {
  /** What a change is about; nothing for a subject this app does not know. */
  subjectOf: (about: string) => string | undefined
  /** That the recovery key signed it. */
  recovery: string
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

/** The changes of an entry, each sentence with its fields: the node gives as many of the one as of the other, in one order. */
export const changesOf = (entry: HistoryEntry): readonly ChangeLine[] => entry.changes.map((said, index) => ({ said, fields: entry.changeDetails?.[index] }))

/** What a change is about, by its name, or by its id where it has no name. */
export const thingOf = (fields: HistoryChange): string | undefined => firstSaid(fields.name, fields.id)

export const isLooking = ({ words, kind }: Looked): boolean => kind !== 'all' || words.trim() !== ''

/** Whether the words name the entry itself, by its number or its signer: they then stand for all of its changes. */
function isNamed(entry: HistoryEntry, words: string, own: OwnWords): boolean {
  const signer = signerOf(entry)
  return [`#${entry.version}`, signer?.said, signer?.name, signer?.key === 'recovery' ? own.recovery : undefined].some((text) => text !== undefined && contains(text, words))
}

/** The changes of an entry that fit what is looked for. A change with no fields is of no kind that is known. */
export function fittingOf(entry: HistoryEntry, { words, kind }: Looked, own: OwnWords): readonly ChangeLine[] {
  const isWhole = isNamed(entry, words, own)
  return changesOf(entry).filter(({ said, fields }) => {
    if (kind !== 'all' && fields?.kind !== kind) return false
    return isWhole || [said, fields?.name, fields?.id, fields?.member, fields === undefined ? undefined : own.subjectOf(fields.about)].some((text) => text !== undefined && contains(text, words))
  })
}

/** Whether an entry has what is looked for. One the node does not keep says nothing that could be looked for. */
export const fits = (entry: HistoryEntry, looked: Looked, own: OwnWords): boolean =>
  !isLooking(looked) || (entry.isKept && (fittingOf(entry, looked, own).length > 0 || (looked.kind === 'all' && isNamed(entry, looked.words, own))))

/** The entries as lines, newest first as they are given, with those not kept that follow each other as one gap. */
export const linesOf = (newestFirst: readonly HistoryEntry[]): readonly HistoryLine[] =>
  newestFirst.reduce<readonly HistoryLine[]>((lines, entry) => {
    if (entry.isKept) return [...lines, { entry }]
    const above = lines.at(-1)
    if (above !== undefined && 'gap' in above && above.gap.first === entry.version + 1) return [...lines.slice(0, -1), { gap: { first: entry.version, last: above.gap.last } }]
    return [...lines, { gap: { first: entry.version, last: entry.version } }]
  }, [])

/** The lines under the day each was signed on; `dayOf` says the day of a moment as the viewer reads it. */
export const daysOf = (lines: readonly HistoryLine[], dayOf: (at: string) => string): readonly HistoryDay[] =>
  lines.reduce<readonly HistoryDay[]>((days, line) => {
    const at = 'entry' in line ? line.entry.at : undefined
    const last = days.at(-1)
    const isSameDay = last !== undefined && (at === undefined || (last.at !== undefined && dayOf(last.at) === dayOf(at)))
    return isSameDay ? [...days.slice(0, -1), { at: last.at, lines: [...last.lines, line] }] : [...days, { at, lines: [line] }]
  }, [])
