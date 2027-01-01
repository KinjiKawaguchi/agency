import type { Custody } from '../../../bindings/Custody'
import type { HeldApprovalTerms } from '../../../bindings/HeldApprovalTerms'
import type { RootChangeKind, RootChangeRef } from './clientApi'
import { MalformedAnswer } from './malformedAnswer'

/**
 * What `GET /api/orgs/<org>/root-changes/<id>/approval` answered, read strictly: the sheet is drawn from `change` and the digest the
 * browser signs is computed from the same object, so what the owner is shown is what the approval names. A field this page does not
 * read is refused and not dropped, since the root's node digests every field it holds and would refuse the approval after the owner
 * was asked; so is a kind the page does not know, and a change of another org than the terms' (as `agency-client-protocol` reads them).
 */
export type HeldTerms = Omit<HeldApprovalTerms, 'change'> & { change: ReadChange }

/** The kinds the page reads: every one but a new KPI, which no device approves (`rank_needed`) and whose `newKpi` the sheet does not show. */
export type ReadKind = Exclude<RootChangeKind, 'addKpi'>

/**
 * A held change as the page reads it, every field of which the sheet shows. Without `changeDetails`, which the digest leaves out: no device approves a change that has them, so terms that carry
 * them are refused as a field the page does not read.
 */
export type ReadChange = Omit<RootChangeRef, 'kind' | 'newKpi' | 'changeDetails'> & { kind: ReadKind }

/** Every kind the page reads: a kind added to the protocol is a compile error here until it is read or left out by name. */
const KINDS: Record<ReadKind, true> = {
  addMember: true, addDevice: true, removeDevice: true, renameDevice: true, claimSeat: true, setAim: true, clearAim: true,
  setTarget: true, clearTarget: true, setUnitBudget: true, clearUnitBudget: true, unitChange: true, setTalkCustody: true,
}

const CUSTODIES: Record<Custody, true> = { hardware: true, browser: true, file: true }

const MOST_U32 = 4_294_967_295

type Reader = (value: unknown) => boolean
const isText: Reader = (value) => typeof value === 'string'
const isCustody: Reader = (value) => typeof value === 'string' && Object.hasOwn(CUSTODIES, value)
const isCount: Reader = (value) => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0
const isU32: Reader = (value) => isCount(value) && (value as number) <= MOST_U32
const isTexts: Reader = (value) => Array.isArray(value) && value.every(isText)
const isCustodies: Reader = (value) => Array.isArray(value) && value.every(isCustody)

/** The fields of a held change, each with what its value must be; `what` and `receivedAt` are read but never digested. */
const CHANGE_FIELDS: Readonly<Record<keyof ReadChange, { read: Reader; isRequired: boolean }>> = {
  id: { read: isText, isRequired: true },
  org: { read: isText, isRequired: true },
  kind: { read: (value) => typeof value === 'string' && Object.hasOwn(KINDS, value), isRequired: true },
  member: { read: isText, isRequired: true },
  label: { read: isText, isRequired: false },
  device: { read: isText, isRequired: false },
  key: { read: isText, isRequired: false },
  keyCustody: { read: isCustody, isRequired: false },
  team: { read: isText, isRequired: false },
  epic: { read: isText, isRequired: false },
  kpi: { read: isText, isRequired: false },
  replaces: { read: isText, isRequired: false },
  unit: { read: isText, isRequired: false },
  value: { read: isText, isRequired: false },
  by: { read: isText, isRequired: false },
  weeklyBudgetUsd: { read: isU32, isRequired: false },
  after: { read: isCount, isRequired: false },
  changes: { read: isTexts, isRequired: false },
  custody: { read: isCustodies, isRequired: false },
  what: { read: isText, isRequired: true },
  receivedAt: { read: isText, isRequired: true },
}

const TERMS_FIELDS: Readonly<Record<keyof HeldApprovalTerms, Reader>> = {
  org: isText,
  root: isText,
  account: isText,
  after: isCount,
  afterDigest: isText,
  custody: isCustody,
  change: (value) => typeof value === 'object' && value !== null && !Array.isArray(value),
}

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether every key of `given` is one of `fields`, every required one is there, and each value reads; a `null` is no value. */
function holds(given: Record<string, unknown>, fields: Readonly<Record<string, { read: Reader; isRequired: boolean }>>): boolean {
  const known = Object.keys(given).every((key) => Object.hasOwn(fields, key))
  const present = Object.entries(fields).every(([key, field]) => (Object.hasOwn(given, key) ? field.read(given[key]) : !field.isRequired))
  return known && present
}

/**
 * The terms, or `MalformedAnswer` for anything this page would not digest exactly as it shows it. An empty `changes` is left out, as
 * the protocol writes the change without it.
 */
export function readHeldTerms(raw: unknown): HeldTerms {
  if (!isObject(raw) || !holds(raw, Object.fromEntries(Object.entries(TERMS_FIELDS).map(([key, read]) => [key, { read, isRequired: true }])))) throw new MalformedAnswer('approval terms')
  const given = raw.change as Record<string, unknown>
  if (!holds(given, CHANGE_FIELDS) || given.org !== raw.org) throw new MalformedAnswer('held change')
  const { changes, ...rest } = given
  const change = (Array.isArray(changes) && changes.length > 0 ? { ...rest, changes } : rest) as ReadChange
  return { ...(raw as Omit<HeldApprovalTerms, 'change'>), change }
}
