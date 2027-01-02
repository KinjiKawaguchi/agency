// The fields of one change of an org version, as the history and a held change give them, read once and strictly: what is not of its form refuses the answer, and a word, a value or a part that came
// after this app is left out, with the change then marked as one whose sentence says more. The tables below are complete by type: a value added to the protocol is a compile error here until it is read.
import type { ChangeKind } from '../../../bindings/ChangeKind'
import type { ChangeOutcome } from '../../../bindings/ChangeOutcome'
import type { ChangeStep } from '../../../bindings/ChangeStep'
import type { ChangeSubject } from '../../../bindings/ChangeSubject'
import type { HistoryChange } from '../../../bindings/HistoryChange'
import type { KeyTerm } from '../../../bindings/KeyTerm'
import type { KpiUnit } from '../../../bindings/KpiUnit'
import type { NamedId } from '../../../bindings/NamedId'
import { printable } from '../shared/printable'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>
/** Reads one value; `what` names it in a refusal. Nothing for what came after this app. */
type Read<T> = (value: unknown, what: string) => T | undefined

const isObject = (value: unknown): value is Raw => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Text from the org's own versions, which may be empty. */
const text: Read<string> = (value, what) => {
  if (typeof value !== 'string') throw new MalformedAnswer(what)
  return printable(value)
}

const id: Read<string> = (value, what) => {
  if (value === '') throw new MalformedAnswer(what)
  return text(value, what)
}

const count: Read<number> = (value, what) => {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new MalformedAnswer(what)
  return value
}

const flag: Read<boolean> = (value, what) => {
  if (typeof value !== 'boolean') throw new MalformedAnswer(what)
  return value
}

const wordOf = <T extends string>(words: Readonly<Record<T, true>>): Read<T> => (value, what) => {
  if (typeof value !== 'string') throw new MalformedAnswer(what)
  return Object.hasOwn(words, value) ? (value as T) : undefined
}

/** A list, or nothing where one entry cannot be read: a list with one left out would say less than the node does. */
const listOf = <T>(read: Read<T>): Read<T[]> => (value, what) => {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  const all = value.map((one) => read(one, what))
  return all.every((one): one is NonNullable<typeof one> => one !== undefined) ? all : undefined
}

/** The parts of a value, each with what reads it. One that has a part this app does not know is left out whole. */
const partsOf = <T extends object>(parts: { readonly [Part in keyof T]-?: Read<NonNullable<T[Part]>> }, optional: readonly (keyof T & string)[] = []): Read<T> => (value, what) => {
  if (!isObject(value)) throw new MalformedAnswer(what)
  const given = Object.keys(value)
  if (!given.every((part) => Object.hasOwn(parts, part))) return undefined
  const known = Object.keys(parts) as (keyof T & string)[]
  if (known.some((part) => !Object.hasOwn(value, part) && !optional.includes(part))) throw new MalformedAnswer(what)
  const read = known.filter((part) => Object.hasOwn(value, part)).map((part) => [part, parts[part](value[part], what)] as const)
  return read.every(([, one]) => one !== undefined) ? (Object.fromEntries(read) as T) : undefined
}

type KeyIn<T> = T extends unknown ? keyof T & string : never
type ValueIn<T, Key> = T extends unknown ? (Key extends keyof T ? T[Key] : never) : never

/** One named value of several that are possible. */
const choiceOf = <T extends object>(values: { readonly [Key in KeyIn<T>]: Read<ValueIn<T, Key>> }): Read<T> => (value, what) => {
  if (!isObject(value)) throw new MalformedAnswer(what)
  const [name, ...others] = Object.keys(value)
  if (others.length > 0) throw new MalformedAnswer(what)
  if (name === undefined || !Object.hasOwn(values, name)) return undefined
  const read = values[name as KeyIn<T>](value[name], what)
  return read === undefined ? undefined : ({ [name]: read } as T)
}

const named = partsOf<NamedId>({ id, name: text }, ['name'])
const custody = wordOf({ hardware: true, browser: true, file: true })
const aim = partsOf({ epic: text, kpi: named })
const proofMode = wordOf({ warn: true, require: true })

const SUBJECTS: Readonly<Record<ChangeSubject, true>> = {
  org: true, root: true, recoveryKey: true, sequencerKey: true, unitKey: true, revokedKeys: true, member: true, device: true, department: true, team: true, weeklyBudget: true, kpi: true, seat: true,
  externalParty: true, agent: true, node: true,
}

const STEPS: Readonly<Record<ChangeStep, true>> = {
  movedToUnits: true, unnamed: true, unitTurned: true, placed: true, newKey: true, firstKey: true, noKey: true, hostsTeams: true, person: true, noHead: true, noOwner: true, noAdder: true, noTalkCustody: true, noNodeProof: true, noJob: true, briefGiven: true, briefChanged: true,
  briefCleared: true, noRunsOn: true, idRetired: true, idFreeAgain: true, practicesGiven: true, practicesChanged: true, practicesCleared: true, noRuntime: true, noSevenDayThreshold: true, noUnit: true, noCustody: true,
  teamOwnerAnswers: true, askAboutGiven: true, askAboutChanged: true, askAboutCleared: true, hostedByRoot: true, notHostedByRoot: true, noPlan: true, shownToTeams: true, notShownToTeams: true,
}

const unitName = wordOf<KpiUnit['unit']>({ money: true, percent: true, count: true, ratio: true, seconds: true })

/** A KPI's unit; money alone has a currency. */
const kpiUnit: Read<KpiUnit> = (value, what) => {
  const read = partsOf<{ unit: KpiUnit['unit']; currency?: string }>({ unit: unitName, currency: id }, ['currency'])(value, what)
  if (read === undefined) return undefined
  if ((read.unit === 'money') !== (read.currency !== undefined)) throw new MalformedAnswer(what)
  return read as KpiUnit
}

const keyTerm = choiceOf<KeyTerm>({
  account: id,
  pairingCode: text,
  mostUnits: count,
  mostAgents: count,
  under: named,
  reach: partsOf({ wholeSubtree: flag, units: listOf(named), agents: listOf(named) }),
  externals: listOf(named),
  weeklyBudgetsUsd: count,
  until: text,
  versionsPerHour: count,
  versionsPerDay: count,
  removalsPerVersion: count,
  removalsPerHour: count,
  without: wordOf({ under: true, until: true, versionsPerHour: true, versionsPerDay: true, removalsPerVersion: true, removalsPerHour: true }),
})

const outcome = choiceOf<ChangeOutcome>({
  weeklyBudgetUsd: count,
  unit: text,
  inUnit: named,
  node: text,
  role: wordOf({ member: true, answerer: true }),
  root: wordOf({ newKey: true, recoveryStarted: true, recoveryCancelled: true }),
  account: id,
  step: wordOf(STEPS),
  name: text,
  head: named,
  owner: named,
  addedBy: named,
  talkCustody: listOf(custody),
  takes: named,
  givesUp: named,
  nodeProof: proofMode,
  nodeProofChanged: proofMode,
  keyTerms: listOf(keyTerm),
  keys: count,
  job: text,
  runsOn: partsOf({ product: text, model: text, effort: text }, ['model', 'effort']),
  workingSections: listOf(text),
  runtime: text,
  sevenDayThreshold: count,
  fundingReader: named,
  fundingReaderKey: named,
  noFundingReader: named,
  proofKey: text,
  noProofKey: text,
  custody,
  addedAt: text,
  answeredBy: listOf(named),
  plannedWeeklyBudgetUsd: count,
  plannedShares: partsOf({ newFeature: count, improvement: count, maintenance: count, debt: count, incident: count }),
  aim,
  noAim: aim,
  kpiKind: wordOf({ business: true, product: true }),
  kpiUnit,
  goodWhen: wordOf({ higher: true, lower: true }),
  target: partsOf({ kpi: named, value: text, by: text }),
  noTarget: named,
  takesPart: partsOf({ participant: id, kind: wordOf(SUBJECTS), knownAs: named }, ['kind']),
  takesNoPart: id,
})

/** A subject this app does not know is kept as the node gave it (docs/protocol.md): a screen draws it as a change of something else. */
const subject = id as Read<ChangeSubject>

const KINDS: Readonly<Record<ChangeKind, true>> = { added: true, changed: true, removed: true }

const kind: Read<ChangeKind> = (value, what) => {
  const read = wordOf(KINDS)(value, what)
  if (read === undefined) throw new MalformedAnswer(what)
  return read
}

const FIELDS: { readonly [Field in keyof HistoryChange]-?: Read<NonNullable<HistoryChange[Field]>> } = {
  kind, about: subject, id, name: text, member: id, agent: named, place: text, unit: id, became: outcome, was: outcome, saysAll: flag,
}

/**
 * The fields of a change. `saysAll` is the node's word of the fields it gave, so it is kept only where this app read each of them: of any other the sentence says more.
 */
function changeOf(raw: unknown): HistoryChange {
  if (!isObject(raw)) throw new MalformedAnswer('change')
  for (const needed of ['kind', 'about']) if (!Object.hasOwn(raw, needed)) throw new MalformedAnswer(`${needed} of a change`)
  const known = Object.keys(FIELDS) as (keyof HistoryChange)[]
  const read = known.filter((field) => raw[field] !== undefined).map((field) => [field, FIELDS[field](raw[field], `${field} of a change`)] as const)
  const change = Object.fromEntries(read.filter(([, value]) => value !== undefined)) as HistoryChange
  const isAllRead = Object.keys(raw).every((field) => Object.hasOwn(FIELDS, field)) && read.every(([, value]) => value !== undefined)
  return change.saysAll === true && !isAllRead ? { ...change, saysAll: false } : change
}

/** The fields of each of `sentences` changes, in the same order: a screen pairs them by place. */
export function readChangeDetails(raw: unknown, sentences: number): HistoryChange[] {
  if (!Array.isArray(raw) || raw.length !== sentences) throw new MalformedAnswer('change details')
  return raw.map(changeOf)
}
