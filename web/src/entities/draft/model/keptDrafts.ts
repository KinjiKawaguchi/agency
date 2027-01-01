import { isDraft, type Draft, type Drafts } from './drafts'

/** How the drafts of an account stand in the tab's storage, for the fields that hold one. */
export interface DraftStorage {
  /** The last write of the drafts worked: false once one failed, until a write works again. */
  isKept: boolean
  /** The store held a value that could not be read, and no write has replaced it yet. */
  isUnreadable: boolean
}

interface Kept extends DraftStorage {
  drafts: Drafts
  /** What the store held as this was read or written. */
  raw: string | null
}

/** Where drafts were kept with no word of whose they are: they are shown to nobody. */
const OF_NOBODY = 'agency.drafts'
const keyOf = (account: string): string => `agency.drafts.${account}`

/** For an account not read yet. */
export const NO_DRAFTS: Kept = { drafts: new Map(), raw: null, isKept: true, isUnreadable: false }

/** What was last read or written for each account: the same object until something changes, and all there is of a draft that the store did not take. */
const known = new Map<string, Kept>()
const listeners = new Set<() => void>()

export const onDraftsChange = (listener: () => void): (() => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

/** What the store holds, or nothing when it holds nothing or cannot be read at all (storage that is blocked is not a value that cannot be read). */
function storedValue(account: string): string | null {
  try {
    window.sessionStorage.removeItem(OF_NOBODY)
    return window.sessionStorage.getItem(keyOf(account))
  } catch {
    return null
  }
}

const isEntry = (entry: unknown): entry is readonly [string, Draft] => Array.isArray(entry) && typeof entry[0] === 'string' && isDraft(entry[1])

// Stryker disable BlockStatement: the catch gives undefined with or without the return in it, as a function that ends does
const parsed = (raw: string): unknown => {
  try {
    return JSON.parse(raw)
  } catch {
    return undefined
  }
}
// Stryker restore BlockStatement

/** The store can hold what cannot be read: a value that is not a list, one that does not parse, or an entry of the wrong shape (the entries that read are kept). */
function keptIn(raw: string | null): Kept {
  if (raw === null) return NO_DRAFTS
  const stored = parsed(raw)
  if (!Array.isArray(stored)) return { ...NO_DRAFTS, raw, isUnreadable: true }
  const entries = stored.filter(isEntry)
  return { drafts: new Map(entries), raw, isKept: true, isUnreadable: entries.length !== stored.length }
}

/**
 * The drafts of an account. They live in the tab's session storage, so a reload (to sign in again, say) keeps what it wrote, and another account that signs in on the same tab finds only
 * its own. Storage can be missing or full; then drafts last until the page closes.
 */
export function keptDrafts(account: string): Kept {
  const raw = storedValue(account)
  const last = known.get(account)
  if (last?.raw === raw) return last
  const kept = keptIn(raw)
  known.set(account, kept)
  return kept
}

function stores(account: string, raw: string | null): boolean {
  try {
    if (raw === null) window.sessionStorage.removeItem(keyOf(account))
    else window.sessionStorage.setItem(keyOf(account), raw)
    return true
  } catch {
    return false
  }
}

/** Changes the drafts of an account, whichever account is on the page by then. A stored value that could not be read is left as it is until a write works, which replaces it. */
export function changeDrafts(account: string, how: (drafts: Drafts) => Drafts): void {
  const now = keptDrafts(account)
  const drafts = how(now.drafts)
  if (drafts === now.drafts) return
  const raw = drafts.size === 0 ? null : JSON.stringify([...drafts])
  const isKept = stores(account, raw)
  known.set(account, { drafts, raw: isKept ? raw : now.raw, isKept, isUnreadable: now.isUnreadable && !isKept })
  for (const listener of listeners) listener()
}

/**
 * What loading the page anew does to `known`: a draft that the store did not take ends with the page. One test after another has the same page, so their setup (`src/test/setup.ts`) does this
 * where it clears the store. The app never does: it would lose what somebody wrote. So the folder's index does not give it, and a test looks through the sources for it.
 */
export const forgetAsOnANewPage = (): void => known.clear()
