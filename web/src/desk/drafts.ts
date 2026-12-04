/** What the viewer has typed or picked for one item, kept until it is sent. */
export interface Draft {
  text: string
  choice: string | null
}

export const EMPTY_DRAFT: Draft = { text: '', choice: null }

export type Drafts = ReadonlyMap<string, Draft>

export const draftOf = (drafts: Drafts, key: string): Draft => drafts.get(key) ?? EMPTY_DRAFT

export const withDraft = (drafts: Drafts, key: string, change: Partial<Draft>): Drafts =>
  new Map([...drafts, [key, { ...draftOf(drafts, key), ...change }]])

export const withoutDraft = (drafts: Drafts, key: string): Drafts => new Map([...drafts].filter(([one]) => one !== key))

const STORAGE_KEY = 'agency.drafts'

const isDraft = (value: unknown): value is Draft =>
  typeof value === 'object' && value !== null && 'text' in value && typeof value.text === 'string' && 'choice' in value && (value.choice === null || typeof value.choice === 'string')

/**
 * Drafts live in the tab's session storage, so a reload (to sign in again, say) keeps what the viewer wrote.
 * Storage can be missing or full; then drafts simply last until the page closes.
 */
export function loadDrafts(): Drafts {
  return readStoredDrafts().drafts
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

const parsed = (raw: string): unknown => {
  try {
    return JSON.parse(raw)
  } catch {
    return undefined
  }
}

/** Whether the drafts were stored: false when the write failed, and the drafts then stay in memory only (a reload loses them). */
export function saveDrafts(drafts: Drafts): boolean {
  try {
    window.sessionStorage.setItem(STORAGE_KEY, JSON.stringify([...drafts]))
    return true
  } catch {
    return false
  }
}
