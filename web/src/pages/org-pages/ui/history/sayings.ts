import type { ChangeKind, ChangeSubject, HistoryChange, HistoryEntry } from '@/api/clientApi'
import type { Messages } from '@/i18n/en'
import { signerOf } from './signer'

/** One change in the viewer's words: the name of what it is about stands out, what was done to it follows, and what or whose it is stands small at the end. */
export interface Saying {
  name: string
  rest: string
  aside: string | undefined
}

export type SayingWords = Pick<Messages['history'], 'done' | 'subjects'>

/** What has no name of its own: its word stands for it, and a name that the node gives is the one of who holds it. */
const NAMELESS: ReadonlySet<ChangeSubject> = new Set(['root', 'recoveryKey', 'sequencerKey', 'revokedKeys'] satisfies ChangeSubject[])

const isKnown = (about: string, { subjects }: SayingWords): about is ChangeSubject => Object.hasOwn(subjects, about)
const firstSaid = (...texts: readonly (string | undefined)[]): string | undefined => texts.find((text) => text !== undefined && text !== '')

/** What was done, in the words of what it was done to where they are not the usual ones. */
function restOf(about: ChangeSubject, kind: ChangeKind, { done }: SayingWords): string {
  const said: Partial<Record<ChangeSubject, Record<ChangeKind, string>>> = done
  return (said[about] ?? done.usual)[kind]
}

/**
 * A change by its fields. Nothing where the page cannot say it truly: a change of something that this app does not know (its name may be the name of what it is on, as a budget's is), or one with
 * no name; the node's own sentence stands there then.
 */
export function sayingOf({ kind, about, id, name, member }: HistoryChange, names: ReadonlyMap<string, string>, words: SayingWords): Saying | undefined {
  if (!isKnown(about, words)) return undefined
  const rest = restOf(about, kind, words)
  const holder = member === undefined ? undefined : (names.get(member) ?? member)
  // A recovery that starts or is cancelled comes with the same fields as a new root key: only with who holds it is it known to be a change of that.
  if (about === 'root' && firstSaid(name, member) === undefined) return undefined
  if (NAMELESS.has(about)) return { name: words.subjects[about], rest, aside: firstSaid(name, holder) }
  const thing = firstSaid(name, id)
  if (thing === undefined) return undefined
  // What has words of its own says already what it is.
  return { name: thing, rest, aside: holder ?? (Object.hasOwn(words.done, about) ? undefined : words.subjects[about]) }
}

/** What can be changed in more ways than `sayingOf` tells apart: another key, a new role, who may write to a team, who may read a node's funding. */
const MANY_WAYS: ReadonlySet<ChangeSubject> = new Set(['org', 'member', 'device', 'department', 'team', 'agent', 'node'] satisfies ChangeSubject[])

/** The sentences that say no more than `sayingOf` does, as the node writes them for these fields. */
const plainOf = ({ about, id, name, member }: HistoryChange): readonly string[] =>
  about === 'org' ? [`rename the org to ${name}`] : about === 'device' ? [`change device ${id} of ${member}`] : about === 'member' ? [`change member ${id}`, `add member ${id} (${name})`] : [`change ${about} ${id}`]

/**
 * The node's sentence where it says more than the page does in the viewer's words: a right that somebody got or lost is never only "changed". A sentence that is not known is one of these. What a
 * budget became stands in the entry's record alone: the page says already that the budget changed.
 */
export function moreOf(said: string, fields: HistoryChange): string | undefined {
  const { kind, about } = fields
  const canSayMore = about === 'unitKey' || (kind === 'changed' && MANY_WAYS.has(about)) || (kind === 'added' && about === 'member')
  return canSayMore && !plainOf(fields).includes(said) ? said : undefined
}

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
