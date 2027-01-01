import type { ChangeKind, ChangeOutcome, ChangeSubject, HistoryChange, HistoryEntry } from '@/api/clientApi'
import type { Messages } from '@/i18n/en'
import { signerOf } from './signer'

/** One change in the viewer's words: the name of what it is about stands out, what was done to it follows, and what or whose it is stands small at the end. */
export interface Saying {
  name: string
  rest: string
  aside: string | undefined
  /** It says all that the node's sentence says: the fields told what became of the thing. */
  isWhole?: boolean
}

export type SayingWords = Pick<Messages['history'], 'done' | 'subjects' | 'became'>

/** What has no name of its own: its word stands for it, and a name that the node gives is the one of who holds it. */
const NAMELESS: ReadonlySet<ChangeSubject> = new Set(['root', 'recoveryKey', 'sequencerKey', 'revokedKeys'] satisfies ChangeSubject[])

const isKnown = (about: string, { subjects }: SayingWords): about is ChangeSubject => Object.hasOwn(subjects, about)
const firstSaid = (...texts: readonly (string | undefined)[]): string | undefined => texts.find((text) => text !== undefined && text !== '')

/** What was done, in the words of what it was done to where they are not the usual ones. */
function restOf(about: ChangeSubject, kind: ChangeKind, { done }: SayingWords): string {
  const said: Partial<Record<ChangeSubject, Record<ChangeKind, string>>> = done
  return (said[about] ?? done.usual)[kind]
}

/** What a team is under; what else moves is in a unit. */
const MOVES_UNDER: ReadonlySet<ChangeSubject> = new Set(['department', 'team'] satisfies ChangeSubject[])
const MOVES_INTO: ReadonlySet<ChangeSubject> = new Set(['agent', 'member', 'seat'] satisfies ChangeSubject[])

/** An amount with its thousands apart, as both languages write it. */
const amountOf = (usd: number): string => usd.toLocaleString('en-US')

/** What became of the thing, in words. Nothing where the fields go together in a way this app does not know: the change is said as without it. */
function becameOf(kind: ChangeKind, about: ChangeSubject, became: ChangeOutcome, words: SayingWords['became']): string | undefined {
  if (kind === 'removed') return undefined
  if ('weeklyBudgetUsd' in became) {
    if (about !== 'weeklyBudget') return undefined
    return (kind === 'added' ? words.budgetSet : words.budgetChanged)(amountOf(became.weeklyBudgetUsd))
  }
  if ('role' in became) {
    if (about !== 'member') return undefined
    if (kind === 'changed') return words.role[became.role]
    return became.role === 'answerer' ? words.addedAsAnswerer : undefined
  }
  if (kind === 'added') return undefined
  if ('root' in became) return about === 'root' ? words.root[became.root] : undefined
  if ('node' in became) return about === 'team' && became.node !== '' ? words.movedToNode(became.node) : undefined
  if (!('unit' in became) || became.unit === '') return undefined
  return MOVES_UNDER.has(about) ? words.movedUnder(became.unit) : MOVES_INTO.has(about) ? words.movedTo(became.unit) : undefined
}

/** The node's line on where an added team runs: it has the node for its place, and nothing became of it. */
const nodeOf = ({ kind, about, place }: HistoryChange): string | undefined => (kind === 'changed' && about === 'team' ? firstSaid(place) : undefined)

/** What a change by its fields says whole: what became of the thing, or where an added team runs. */
function wholeOf(fields: HistoryChange, about: ChangeSubject, { became: words }: SayingWords): string | undefined {
  if (fields.became !== undefined) return becameOf(fields.kind, about, fields.became, words)
  const node = nodeOf(fields)
  return node === undefined ? undefined : words.placedOnNode(node)
}

/**
 * A change by its fields. Nothing where the page cannot say it truly: a change of something that this app does not know (its name may be the name of what it is on, as a budget's is), or one with
 * no name; the node's own sentence stands there then.
 */
export function sayingOf(fields: HistoryChange, names: ReadonlyMap<string, string>, words: SayingWords): Saying | undefined {
  const { kind, about, id, name, member, place } = fields
  if (!isKnown(about, words)) return undefined
  const whole = wholeOf(fields, about, words)
  const rest = whole ?? restOf(about, kind, words)
  const holder = member === undefined ? undefined : (names.get(member) ?? member)
  // From a node that does not say what became of it, a recovery that starts or is cancelled comes with the same fields as a new root key: only with who holds it is it known to be a change of that.
  if (about === 'root' && whole === undefined && firstSaid(name, member) === undefined) return undefined
  if (NAMELESS.has(about)) return { name: words.subjects[about], rest, aside: firstSaid(name, holder), ...(whole === undefined ? {} : { isWhole: true }) }
  const thing = firstSaid(name, id)
  if (thing === undefined) return undefined
  // What became of a thing says where it is now, or needs no place.
  if (whole !== undefined && kind === 'changed') return { name: thing, rest, aside: undefined, isWhole: true }
  // What it was put in, or whose it is, by the name that the version itself gives; from a node that does not give it, by the newest name of who holds it. What has words of its own says already what it is.
  const aside = firstSaid(place, holder) ?? (Object.hasOwn(words.done, about) ? undefined : words.subjects[about])
  return { name: thing, rest, aside, ...(whole === undefined ? {} : { isWhole: true }) }
}

/** What can be changed in more ways than `sayingOf` tells apart: another key, a new role, who may write to a team, who may read a node's funding. */
const MANY_WAYS: ReadonlySet<ChangeSubject> = new Set(['org', 'member', 'device', 'department', 'team', 'agent', 'node'] satisfies ChangeSubject[])

/** The sentences that say no more than `sayingOf` does, as the node writes them for these fields. */
const plainOf = ({ about, id, name, member }: HistoryChange): readonly string[] =>
  about === 'org' ? [`rename the org to ${name}`] : about === 'device' ? [`change device ${id} of ${member}`] : about === 'member' ? [`change member ${id}`, `add member ${id} (${name})`] : [`change ${about} ${id}`]

/**
 * The node's sentence where it says more than the page does in the viewer's words: a right that somebody got or lost is never only "changed". The node marks each line whose fields say all of its
 * sentence; what became of the thing is then in them, and where `saying` has no words for that, the sentence has. A sentence that is known to say only that the thing changed never stands beside the
 * page's words. From a node that gives no mark, a sentence that is not known says more; what a budget became stands in the entry's record alone there, since the page says already that the budget
 * changed.
 */
export function moreOf(said: string, fields: HistoryChange, saying?: Saying): string | undefined {
  const { kind, about, saysAll } = fields
  if (plainOf(fields).includes(said)) return undefined
  if (saysAll === false) return said
  if (saying?.isWhole === true) return undefined
  if (saysAll === true) return fields.became === undefined ? undefined : said
  const canSayMore = about === 'unitKey' || (kind === 'changed' && MANY_WAYS.has(about)) || (kind === 'added' && about === 'member')
  return canSayMore ? said : undefined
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
