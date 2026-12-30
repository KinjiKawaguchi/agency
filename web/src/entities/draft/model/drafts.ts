import { PLACE_ID, type Place } from '@/shared/lib/placeId'

/** What the viewer has typed or picked for one item, kept until it is sent: the words, the option, and the place of the request's page the words are about, when they are about one. */
export interface Draft {
  text: string
  choice: string | null
  place?: Place
}

export const EMPTY_DRAFT: Draft = { text: '', choice: null }

/** What is chosen after the option `key` is pressed: that option, or nothing when it was the chosen one (a choice is taken back by pressing it again, before deciding). */
export const choiceAfterPress = (choice: string | null, key: string): string | null => (choice === key ? null : key)

export type Drafts = ReadonlyMap<string, Draft>

export const draftOf = (drafts: Drafts, key: string): Draft => drafts.get(key) ?? EMPTY_DRAFT

export const withDraft = (drafts: Drafts, key: string, change: Partial<Draft>): Drafts =>
  new Map([...drafts, [key, { ...draftOf(drafts, key), ...change }]])

export const withoutDraft = (drafts: Drafts, key: string): Drafts => new Map([...drafts].filter(([one]) => one !== key))

/** Clear the draft that went to the outbox while keeping any edits made during signing. */
export const afterDraftSent = (drafts: Drafts, key: string, sent: Draft): Drafts =>
  isSameDraft(draftOf(drafts, key), sent) ? withoutDraft(drafts, key) : drafts

const STORAGE_KEY = 'agency.drafts'

const isPlace = (value: unknown): value is Place =>
  typeof value === 'object' && value !== null && 'id' in value && typeof value.id === 'string' && PLACE_ID.test(value.id) && 'heading' in value && typeof value.heading === 'string' && value.heading !== ''

/** A draft as it is kept: its words, its option or none, and a place of the form a page's places have, or none. */
export const isDraft = (value: unknown): value is Draft =>
  typeof value === 'object' &&
  value !== null &&
  'text' in value &&
  typeof value.text === 'string' &&
  'choice' in value &&
  (value.choice === null || typeof value.choice === 'string') &&
  (!('place' in value) || value.place === undefined || isPlace(value.place))

/**
 * Drafts live in the tab's session storage, so a reload (to sign in again, say) keeps what the viewer wrote.
 * Storage can be missing or full; then drafts simply last until the page closes.
 */
export function loadDrafts(): Drafts {
  return readStoredDrafts().drafts
}

/** A draft the outbox gives back: as it is when its place is of a page's form, else its words and its option only. */
export const draftFromKept = (kept: { text: string; choice: string | null; place?: unknown }): Draft => (isDraft(kept as unknown) ? (kept as Draft) : { text: kept.text, choice: kept.choice })

/**
 * A draft the outbox gives back, over what was written on the item since it was sent: the kept words go in front of the new ones, and the option picked since stays.
 * A place is kept only where it is true of all the words: of two sets of words, the one both are about; else the one picked since, or the kept one's.
 */
export const givenBack = (since: Draft, kept: Draft): Draft => {
  const hasNewWords = since.text.trim() !== ''
  const hasKeptWords = kept.text.trim() !== ''
  const includesKept = kept.text !== '' && since.text.startsWith(kept.text)
  const picked = since.place ?? (hasNewWords ? undefined : kept.place)
  const place = hasNewWords && hasKeptWords && !includesKept && !isSamePlace(since.place, kept.place) ? undefined : picked
  const both = hasKeptWords && !includesKept ? `${kept.text}\n\n${since.text}` : since.text
  return { text: hasNewWords ? both : kept.text, choice: since.choice ?? kept.choice, ...(place === undefined ? {} : { place }) }
}

const isEntry = (entry: unknown): entry is readonly [string, Draft] => Array.isArray(entry) && typeof entry[0] === 'string' && isDraft(entry[1])

/**
 * The drafts that were kept, and whether the store holds something that could not be read: a value that is not a list, one that does not parse, or an entry of the wrong shape (the entries
 * that read are kept). A store that holds nothing is not unreadable.
 */
export function readStoredDrafts(): { drafts: Drafts; isUnreadable: boolean } {
  const raw = storedValue()
  if (raw === null) return { drafts: new Map(), isUnreadable: false }
  const stored = parsed(raw)
  if (!Array.isArray(stored)) return { drafts: new Map(), isUnreadable: true }
  const entries = stored.filter(isEntry)
  return { drafts: new Map(entries), isUnreadable: entries.length !== stored.length }
}

/** What the store holds, or nothing when it holds nothing or cannot be read at all (storage that is blocked is not a value that cannot be read). */
function storedValue(): string | null {
  try {
    return window.sessionStorage.getItem(STORAGE_KEY)
  } catch {
    return null
  }
}

// Stryker disable BlockStatement: the catch gives undefined with or without the return in it, as a function that ends does
const parsed = (raw: string): unknown => {
  try {
    return JSON.parse(raw)
  } catch {
    return undefined
  }
}
// Stryker restore BlockStatement

const isSamePlace = (one: Place | undefined, other: Place | undefined): boolean => one?.id === other?.id && one?.heading === other?.heading

function isSameDraft(one: Draft | undefined, other: Draft): boolean {
  // Stryker disable next-line ConditionalExpression,EqualityOperator: a draft is equal to itself field by field, so this line only spares the comparison
  if (one === other) return true
  return one !== undefined && one.text === other.text && one.choice === other.choice && isSamePlace(one.place, other.place)
}

/**
 * What the store holds after the drafts changed from `before` to `after`: the stored drafts with only those changes made to them. Two fields of one tab (a request's and the talk
 * window's) each hold their own copy of the drafts, and one that writes its whole copy would put back what the other had already changed.
 */
function changedOver(stored: Drafts, before: Drafts, after: Drafts): Drafts {
  const kept = new Map(stored)
  for (const key of before.keys()) if (!after.has(key)) kept.delete(key)
  for (const [key, draft] of after) if (!isSameDraft(before.get(key), draft)) kept.set(key, draft)
  return kept
}

/**
 * Whether the drafts were stored: false when the write failed, and the drafts then stay in memory only (a reload loses them). Given the drafts as they were before this change, only what
 * changed is written over what is stored; without them, the drafts are written as they are.
 */
export function saveDrafts(drafts: Drafts, before?: Drafts): boolean {
  try {
    const kept = before === undefined ? drafts : changedOver(readStoredDrafts().drafts, before, drafts)
    window.sessionStorage.setItem(STORAGE_KEY, JSON.stringify([...kept]))
    return true
  } catch {
    return false
  }
}
