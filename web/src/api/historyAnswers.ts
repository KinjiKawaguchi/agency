// The history answer comes from the node and is read once, here, before a screen sees it: the node has worked out what each version was signed
// with and what it changed, so a screen draws that and decides nothing of its own. Every entry has a version and its words; a signature check
// is one of the three the screen can say; the unit and the agent whose key signed it, when it was not the root's, are kept as the node gave them; and each change is made printable (it is text from the org's own versions, which may hold a character
// that reorders a line), so that none is drawn as the node gave it. The signer's and each change's fields are read where the node gives them,
// under the same rule, and are left out where it does not.
import { printable } from '../shared/printable'
import type { ChangeKind, ChangeSubject, HistoryChange, HistoryEntry, HistorySigner, OrgHistory, SignatureCheck, SignerKey } from './clientApi'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>

const asObject = (value: unknown): Raw => (typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Raw) : {})

const version = (value: unknown, what: string): number => {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 1) throw new MalformedAnswer(what)
  return value
}

const optionalText = (value: unknown, what: string): string | undefined => {
  if (value === undefined) return undefined
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const CHANGE_KINDS: readonly ChangeKind[] = ['added', 'changed', 'removed']
const SIGNER_KEYS: readonly SignerKey[] = ['root', 'recovery', 'unit', 'agent']

const oneOf = <T extends string>(words: readonly T[], value: unknown, what: string): T => {
  if (!words.includes(value as T)) throw new MalformedAnswer(what)
  return value as T
}

const optionalId = (value: unknown, what: string): string | undefined => {
  const given = optionalText(value, what)
  return given === undefined ? undefined : printable(given)
}

// A name is a label from the org's versions, which may be empty: it is kept as the node gave it, unlike an id.
const optionalName = (value: unknown, what: string): string | undefined => {
  if (value === undefined) return undefined
  if (typeof value !== 'string') throw new MalformedAnswer(what)
  return printable(value)
}

function signerOf(raw: unknown): HistorySigner {
  const given = asObject(raw)
  const member = optionalId(given.member, 'member of the signer')
  const name = optionalName(given.name, 'name of the signer')
  return {
    key: oneOf(SIGNER_KEYS, given.key, 'signing key'),
    ...(member === undefined ? {} : { member }),
    ...(name === undefined ? {} : { name }),
  }
}

function changeOf(raw: unknown): HistoryChange {
  const given = asObject(raw)
  // A subject this app does not know is kept as the node gave it (docs/protocol.md): a screen draws it as a change of something else.
  const about = optionalId(given.about, 'subject of a change')
  if (about === undefined) throw new MalformedAnswer('subject of a change')
  const id = optionalId(given.id, 'id of a change')
  const name = optionalName(given.name, 'name of a change')
  const member = optionalId(given.member, 'member of a change')
  return {
    kind: oneOf(CHANGE_KINDS, given.kind, 'kind of a change'),
    about: about as ChangeSubject,
    ...(id === undefined ? {} : { id }),
    ...(name === undefined ? {} : { name }),
    ...(member === undefined ? {} : { member }),
  }
}

// One for each sentence of `changes`, in the same order: a screen pairs them by place.
function changeDetailsOf(raw: unknown, sentences: number): HistoryChange[] {
  if (!Array.isArray(raw) || raw.length !== sentences) throw new MalformedAnswer('change details')
  return raw.map(changeOf)
}

function entryOf(raw: unknown): HistoryEntry {
  const given = asObject(raw)
  if (typeof given.isKept !== 'boolean') throw new MalformedAnswer('kept flag')
  if (!Array.isArray(given.changes)) throw new MalformedAnswer('changes')
  const signature = given.signature
  if (signature !== undefined && signature !== 'valid' && signature !== 'invalid' && signature !== 'notChecked') throw new MalformedAnswer('signature')
  if (given.follows !== undefined && typeof given.follows !== 'boolean') throw new MalformedAnswer('follows flag')
  const at = optionalText(given.at, 'time')
  const signedBy = optionalText(given.signedBy, 'signer')
  // The node gives the signer exactly when the signature is valid: a valid one with no signer says nothing of who signed, and is drawn as if it did.
  if (signature === 'valid' && signedBy === undefined) throw new MalformedAnswer('signer of a valid signature')
  const unit = optionalText(given.unit, 'signing unit')
  const agent = optionalText(given.agent, 'signing agent')
  const note = optionalName(given.note, 'agent note')
  return {
    version: version(given.version, 'version'),
    ...(at === undefined ? {} : { at }),
    ...(signature === undefined ? {} : { signature: signature as SignatureCheck }),
    ...(signedBy === undefined ? {} : { signedBy: printable(signedBy) }),
    ...(given.signer === undefined ? {} : { signer: signerOf(given.signer) }),
    ...(unit === undefined ? {} : { unit: printable(unit) }),
    ...(agent === undefined ? {} : { agent: printable(agent) }),
    ...(signature === 'valid' && agent !== undefined && note ? { note } : {}),
    ...(given.follows === undefined ? {} : { follows: given.follows }),
    ...(given.comparedWith === undefined ? {} : { comparedWith: version(given.comparedWith, 'compared version') }),
    changes: given.changes.map((change) => {
      if (typeof change !== 'string' || change === '') throw new MalformedAnswer('change')
      return printable(change)
    }),
    ...(given.changeDetails === undefined ? {} : { changeDetails: changeDetailsOf(given.changeDetails, given.changes.length) }),
    isKept: given.isKept,
  }
}

export function readHistory(raw: unknown): OrgHistory {
  const given = asObject(raw)
  if (!Array.isArray(given.entries)) throw new MalformedAnswer('entries')
  if (given.more !== undefined && typeof given.more !== 'boolean') throw new MalformedAnswer('more flag')
  return { entries: given.entries.map(entryOf), ...(given.more === true ? { more: true } : {}) }
}
