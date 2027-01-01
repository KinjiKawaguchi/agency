// The members answer comes from the node and is read once, here, before a screen sees it: every list is there (the node leaves out only `held`,
// `canInvite` and what a member has no use for), a role and a key kind are ones the screen knows how to say, and an id or a label that is not text refuses the
// whole answer, so that a screen never draws a person it cannot name. The node never sends an address or a key; nothing here reads one.
import type { DeviceClient } from '../../../bindings/DeviceClient'
import { printable } from '../shared/printable'
import type { KeyKind, MemberDevice, OrgMember, OrgMembers, OrgNodeAccount, OrgParty, RootChangeRef } from './clientApi'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>

const asObject = (value: unknown): Raw => (typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Raw) : {})
const asList = (value: unknown, what: string): unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  return value
}

function text(value: unknown, what: string): string {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const optionalText = (value: unknown, what: string): { [key: string]: string } | Record<string, never> => (value === undefined ? {} : { [what]: text(value, what) })

function deviceOf(raw: unknown): MemberDevice {
  const given = asObject(raw)
  const keyKind = given.keyKind
  if (keyKind !== 'ed25519' && keyKind !== 'p256') throw new MalformedAnswer('key kind')
  return {
    id: text(given.id, 'device'),
    label: text(given.label, 'device label'),
    keyKind: keyKind as KeyKind,
    addedAt: text(given.addedAt, 'device time'),
    // A word a newer node says is kept: it only chooses an icon, and refuses no list.
    ...(optionalText(given.client, 'client') as { client?: DeviceClient }),
  }
}

function memberOf(raw: unknown): OrgMember {
  const given = asObject(raw)
  const role = given.role
  if (role !== 'member' && role !== 'answerer') throw new MalformedAnswer('role')
  if (typeof given.isHosted !== 'boolean') throw new MalformedAnswer('hosted flag')
  if (given.hasSignIn !== undefined && typeof given.hasSignIn !== 'boolean') throw new MalformedAnswer('sign-in flag')
  return {
    id: text(given.id, 'member'),
    label: text(given.label, 'member label'),
    role,
    ...(optionalText(given.department, 'department') as { department?: string }),
    ...(optionalText(given.unit, 'unit') as { unit?: string }),
    isHosted: given.isHosted,
    ...(given.hasSignIn === undefined ? {} : { hasSignIn: given.hasSignIn }),
    devices: asList(given.devices, 'devices').map(deviceOf),
  }
}

function partyOf(raw: unknown): OrgParty {
  const given = asObject(raw)
  return {
    id: text(given.id, 'party'),
    label: text(given.label, 'party label'),
    ...(optionalText(given.department, 'department') as { department?: string }),
    ...(optionalText(given.unit, 'unit') as { unit?: string }),
    // What to ask a party about is the org's own words, which an earlier version of the org may hold with a character that reorders a line:
    // `labelsMadePrintable` does not reach the strings of a list, so each topic is made printable here, as the node prints it.
    askAbout: asList(given.askAbout, 'topics').map((topic) => printable(text(topic, 'topic'))),
    answeredBy: asList(given.answeredBy, 'answerers').map((one) => text(one, 'answerer')),
  }
}

// An account that only hosts teams is listed apart from the people, by its id, label and account.
function nodeOf(raw: unknown): OrgNodeAccount {
  const given = asObject(raw)
  return { id: text(given.id, 'node account'), label: text(given.label, 'node account label'), account: text(given.account, 'node account id') }
}

/**
 * The fields a held change is worded from beyond the four every kind has: read leniently, since a screen words a change from the fields it can read and shows the node's own words for
 * the rest, so a field that is not in the form expected is left out and does not take the list away.
 */
function heldFieldsOf(given: Raw): Partial<Pick<RootChangeRef, 'team' | 'epic' | 'kpi' | 'replaces' | 'unit' | 'value' | 'by' | 'weeklyBudgetUsd' | 'custody' | 'changes'>> {
  const one = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)
  const many = (value: unknown): string[] | undefined => (Array.isArray(value) && value.length > 0 && value.every((entry) => one(entry) !== undefined) ? (value as string[]) : undefined)
  const budget = typeof given.weeklyBudgetUsd === 'number' && Number.isSafeInteger(given.weeklyBudgetUsd) && given.weeklyBudgetUsd >= 0 ? given.weeklyBudgetUsd : undefined
  const fields = {
    team: one(given.team), epic: one(given.epic), kpi: one(given.kpi), replaces: one(given.replaces), unit: one(given.unit), value: one(given.value), by: one(given.by),
    weeklyBudgetUsd: budget, custody: many(given.custody), changes: many(given.changes),
  }
  return Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined)) as ReturnType<typeof heldFieldsOf>
}

function heldOf(raw: unknown): RootChangeRef {
  const given = asObject(raw)
  return {
    id: text(given.id, 'held change'),
    org: text(given.org, 'held change org'),
    kind: text(given.kind, 'held change kind') as RootChangeRef['kind'],
    member: text(given.member, 'held change member'),
    ...(optionalText(given.label, 'label') as { label?: string }),
    ...(optionalText(given.device, 'device') as { device?: string }),
    ...heldFieldsOf(given),
    what: text(given.what, 'held change words'),
    receivedAt: text(given.receivedAt, 'held change time'),
  }
}

export function readMembers(raw: unknown): OrgMembers {
  const given = asObject(raw)
  if (given.canInvite !== undefined && typeof given.canInvite !== 'boolean') throw new MalformedAnswer('claim link flag')
  return {
    org: text(given.org, 'org'),
    members: asList(given.members, 'members').map(memberOf),
    ...(given.nodes === undefined ? {} : { nodes: asList(given.nodes, 'node accounts').map(nodeOf) }),
    seats: asList(given.seats, 'seats').map(partyOf),
    externals: asList(given.externals, 'externals').map(partyOf),
    ...(given.held === undefined ? {} : { held: asList(given.held, 'held changes').map(heldOf) }),
    ...(given.canInvite === undefined ? {} : { canInvite: given.canInvite }),
  }
}
