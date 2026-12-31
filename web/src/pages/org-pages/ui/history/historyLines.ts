import type { ChangeKind, HistoryChange, HistoryEntry } from '@/api/clientApi'
import { contains } from '../find/pageSearch'
import type { Saying } from './sayings'
import { signerOf } from './signer'

/** Changes this node does not keep, one after the other: `first` and `last` are the same for one alone. */
export interface Gap {
  first: number
  last: number
  /** The comparison the node gives on the entry immediately above the gap. */
  comparison?: { priorVersion: number; version: number }
}
export type HistoryLine = { entry: HistoryEntry } | { gap: Gap }

/** The lines of one day, newest first. A line whose time is not known stands with the day over it, and has none where it is the first. */
export interface HistoryDay {
  /** A moment of the day, as the node gave it. */
  at: string | undefined
  lines: readonly HistoryLine[]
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
  /** A change by its fields; nothing for one that only the node's sentence says. */
  sayingOf: (fields: HistoryChange) => Saying | undefined
  /** The localized category, whether or not the row uses it as its aside. */
  subjectOf: (about: HistoryChange['about']) => string | undefined
  /** That the recovery key signed it. */
  recovery: string
}

/**
 * Whether the node keeps nothing from before the entry, which is not the first: what it changed is then not known, and the node words it as if the org were made there. An entry that was compared
 * with the one just before it was checked against it too.
 */
export const isFirstKept = ({ version, isKept, signature, comparedWith }: HistoryEntry): boolean => isKept && version > 1 && signature === 'notChecked' && comparedWith === undefined

const moveOf = (change: HistoryChange | undefined) => {
  if (change?.kind !== 'changed' || change.about !== 'team' || !change.id || !change.became || !('node' in change.became) || !change.became.node) return undefined
  return { id: change.id, node: change.became.node }
}

/** One team move has two sentences. Both can be found and both remain in the record. */
const isSameMove = (one: HistoryChange | undefined, other: HistoryChange | undefined): boolean => {
  const first = moveOf(one)
  const second = moveOf(other)
  return first !== undefined && first.id === second?.id && first.node === second.node
}

/** Only a verified version may name the person a device belongs to. Otherwise the page uses a verified name or their id. */
function fieldsOf(entry: HistoryEntry, index: number): HistoryChange | undefined {
  const fields = entry.changeDetails?.[index]
  if (fields?.about !== 'device' || signerOf(entry) !== undefined) return fields
  const { place: _unverified, ...rest } = fields
  return rest
}

/** Search the node's sentences before combining the lines of a move. */
export function changesOf(entry: HistoryEntry, matches?: (line: ChangeLine) => boolean): readonly ChangeLine[] {
  if (isFirstKept(entry)) return []
  const all = entry.changes.map((said, index) => ({ said, fields: fieldsOf(entry, index) }))
  const lines = matches === undefined ? all : all.filter(matches)
  return lines.filter(({ fields }, index) => moveOf(fields) === undefined || lines.findIndex((line) => isSameMove(line.fields, fields)) === index)
}

export const isLooking = ({ words, kind }: Looked): boolean => kind !== 'all' || words.trim() !== ''

/** Whether the words name the entry itself, by its number or its signer: they then stand for all of its changes. */
function isNamed(entry: HistoryEntry, words: string, own: OwnWords): boolean {
  const signer = signerOf(entry)
  return [`#${entry.version}`, signer?.said, signer?.name, signer?.key === 'recovery' ? own.recovery : undefined].some((text) => text !== undefined && contains(text, words))
}

/** The changes of an entry that fit what is looked for. A change with no fields is of no kind that is known. */
export function fittingOf(entry: HistoryEntry, { words, kind }: Looked, own: OwnWords): readonly ChangeLine[] {
  const isWhole = isNamed(entry, words, own)
  return changesOf(entry, ({ said, fields }) => {
    if (kind !== 'all' && fields?.kind !== kind) return false
    const saying = fields === undefined ? undefined : own.sayingOf(fields)
    const subject = fields === undefined ? undefined : own.subjectOf(fields.about)
    return isWhole || [said, fields?.name, fields?.id, fields?.member, saying && `${saying.name}${saying.rest}`, saying?.aside, subject].some((text) => text !== undefined && contains(text, words))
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
    if (above !== undefined && 'gap' in above && above.gap.first === entry.version + 1) return [...lines.slice(0, -1), { gap: { ...above.gap, first: entry.version } }]
    const newer = above && 'entry' in above ? above.entry : undefined
    const comparison = newer?.version === entry.version + 1 && newer.comparedWith !== undefined
      ? { priorVersion: newer.comparedWith, version: newer.version } : undefined
    return [...lines, { gap: { first: entry.version, last: entry.version, ...(comparison === undefined ? {} : { comparison }) } }]
  }, [])

/** The lines under the day each was signed on; `dayOf` says the day of a moment as the viewer reads it. */
export const daysOf = (lines: readonly HistoryLine[], dayOf: (at: string) => string): readonly HistoryDay[] =>
  lines.reduce<readonly HistoryDay[]>((days, line) => {
    const at = 'entry' in line ? line.entry.at : undefined
    const last = days.at(-1)
    const isSameDay = last !== undefined && (at === undefined || (last.at !== undefined && dayOf(last.at) === dayOf(at)))
    return isSameDay ? [...days.slice(0, -1), { at: last.at, lines: [...last.lines, line] }] : [...days, { at, lines: [line] }]
  }, [])
