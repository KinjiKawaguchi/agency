// The decisions that are kept in the browser until the node has taken them, so that a reload or a closed tab loses none. What is read
// back is checked: an entry that is not one is left out, never repaired.
import type { Envelope, Message, Signed } from '../api/clientApi'
import { kindOfEnvelope, type EntryKind, type KeptDecision, type OutboxEntry, type Phase } from './entry'

export const OUTBOX_STORAGE_KEY = 'agency.outbox'

const PHASES: readonly Phase[] = ['sending', 'retrying', 'failed']

const isText = (value: unknown): value is string => typeof value === 'string' && value !== ''

/** An entry as it is kept: a decision kept without a kind takes the kind its envelope names (a `prioritize` sets a priority, any other envelope answers a request). */
type KeptEntry = Omit<KeptDecision, 'kind'> & { kind?: EntryKind }

/** A kept draft's place: none, or an id and a heading that are text (the desk reads the id's form again when it takes the draft back). */
const isKeptPlace = (place: unknown): boolean =>
  place === undefined || (typeof place === 'object' && place !== null && isText((place as { id?: unknown }).id) && isText((place as { heading?: unknown }).heading))

/** The fields every kind has. */
function hasBase(entry: Record<string, unknown>): boolean {
  const draft = entry.draft as { text?: unknown; choice?: unknown; place?: unknown } | undefined
  return (
    [entry.id, entry.org, entry.team, entry.itemKey, entry.createdAt].every(isText) &&
    typeof entry.itemTitle === 'string' &&
    typeof entry.text === 'string' &&
    typeof entry.attempts === 'number' &&
    PHASES.includes(entry.phase as Phase) &&
    typeof draft === 'object' && draft !== null && typeof draft.text === 'string' && (draft.choice === null || typeof draft.choice === 'string') && isKeptPlace(draft.place)
  )
}

/** A decision: its envelope is the entry's own (the same id), and says the kind the entry says; one kept without a kind has only the envelope to say it. */
function isDecision(entry: Record<string, unknown>): entry is KeptEntry & Record<string, unknown> {
  const envelope = entry.envelope as Signed<Envelope> | undefined
  if (typeof envelope !== 'object' || envelope === null || envelope.body?.id !== entry.id || envelope.signature === undefined) return false
  return entry.kind === undefined || (entry.kind !== 'message' && entry.kind === kindOfEnvelope(envelope))
}

/** A message: its signed document is the entry's own (the same id, org and team, to the agent the entry says), so what is kept is what was signed. */
function isMessage(entry: Record<string, unknown>): boolean {
  const signed = entry.signed as Signed<Message> | undefined
  return (
    entry.kind === 'message' &&
    isText(entry.talkWith) &&
    typeof entry.agentLabel === 'string' &&
    typeof signed === 'object' && signed !== null && signed.signature !== undefined &&
    signed.body?.id === entry.id && signed.body.text === entry.text && signed.body.org === entry.org && signed.body.team === entry.team && signed.body.to === entry.talkWith /* shown-ok(lookup): compared with the entry's own target, never drawn */
  )
}

function isEntry(value: unknown): value is OutboxEntry | KeptEntry {
  if (typeof value !== 'object' || value === null) return false
  const entry = value as Record<string, unknown>
  return hasBase(entry) && (entry.kind === 'message' ? isMessage(entry) : isDecision(entry))
}

/** An entry with its kind: a decision kept without one takes the kind its envelope names. */
const withKind = (entry: OutboxEntry | KeptEntry): OutboxEntry => (entry.kind === undefined ? { ...entry, kind: kindOfEnvelope(entry.envelope) } : (entry as OutboxEntry))

/** The kept decisions, oldest first; none when there is nothing, or storage cannot be read. */
export function loadOutbox(storage: Pick<Storage, 'getItem'> | undefined = safeStorage()): OutboxEntry[] {
  return readOutbox(storage) ?? [] /* stand-in-ok(device): a browser store that cannot be read supplies no kept entries */
}

export function readOutbox(storage: Pick<Storage, 'getItem'> | undefined = safeStorage()): OutboxEntry[] | undefined {
  if (storage === undefined) return undefined
  try {
    return outboxFrom(storage.getItem(OUTBOX_STORAGE_KEY))
  } catch {
    return undefined
  }
}

export function outboxFrom(raw: string | null): OutboxEntry[] {
  const stored: unknown = JSON.parse(raw ?? '[]')
  return Array.isArray(stored) ? stored.filter(isEntry).map(withKind) : []
}

/** Keeps the decisions; a storage that is full or refused is not an error of the desk, which still holds them in memory. */
export function saveOutbox(entries: readonly OutboxEntry[], storage: Pick<Storage, 'setItem' | 'removeItem'> | undefined = safeStorage()): boolean {
  if (storage === undefined) return false
  try {
    if (entries.length === 0) storage.removeItem(OUTBOX_STORAGE_KEY)
    else storage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify(entries))
    return true
  } catch {
    return false
  }
}

function safeStorage(): Storage | undefined {
  try {
    return window.localStorage
  } catch {
    return undefined
  }
}
