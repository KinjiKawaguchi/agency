// The org chart answer comes from the node, which has worked out who reports to whom, what each unit holds and what waits in it, so it is read once,
// here, and the screens draw it and work nothing out. An answer a screen cannot draw is refused whole (the node never answers one, so it is a node
// or a client that is wrong, and a half-drawn chart would say something the org does not): a unit before its parent, an id twice, a head, a
// `reportsTo` or a `unit` that names no one, and a count or a name that is not what it should be. The names are text from the org's own definition
// and are made printable, so that none is drawn as the node gave it.
import { printable } from '../shared/printable'
import type { ChartMember, ChartSeat, ChartTeam, ChartUnit, Custody, OrgChart } from './clientApi'
import { MalformedAnswer } from './malformedAnswer'
import { readKpis, readTargets } from './orgChartGoals'

type Raw = Record<string, unknown>

const asObject = (value: unknown): Raw => (typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Raw) : {})

const text = (value: unknown, what: string): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const optionalText = (value: unknown, what: string): string | undefined => (value === undefined ? undefined : text(value, what))

const count = (value: unknown, what: string): number => {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 0) throw new MalformedAnswer(what)
  return value
}

const CUSTODIES: readonly Custody[] = ['hardware', 'browser', 'file']

/**
 * Who may write to the team's agents, as the org's definition says it: left out when it says nothing, which is not "the hardware only" (the team's node then decides). A
 * custody this client does not know is left out of the list, in the order of their rank.
 */
function teamOf(raw: unknown): ChartTeam {
  const given = asObject(raw)
  const node = text(given.node, 'team node')
  if (given.talkCustody === undefined) return { node }
  if (!Array.isArray(given.talkCustody) || given.talkCustody.some((one) => typeof one !== 'string')) throw new MalformedAnswer('team talk custody')
  const listed = given.talkCustody as unknown[]
  return { node, talkCustody: CUSTODIES.filter((one) => listed.includes(one)) }
}

function unitOf(raw: unknown, kpis: OrgChart['kpis']): ChartUnit {
  const given = asObject(raw)
  const holds = asObject(given.holds)
  const parent = optionalText(given.parent, 'unit parent')
  const head = optionalText(given.head, 'unit head')
  const team = given.team === undefined ? undefined : teamOf(given.team)
  const lead = given.runtimeLead === undefined ? undefined : asObject(given.runtimeLead)
  const targets = readTargets(given.targets, kpis)
  const party = lead === undefined ? undefined : optionalText(lead.party, 'runtime lead party')
  return {
    id: text(given.id, 'unit id'),
    label: printable(text(given.label, 'unit label')),
    ...(parent === undefined ? {} : { parent }),
    ...(head === undefined ? {} : { head }),
    ...(team === undefined ? {} : { team }),
    holds: { people: count(holds.people, 'people held'), agents: count(holds.agents, 'agents held') },
    ...(given.waiting === undefined ? {} : { waiting: count(given.waiting, 'waiting') }),
    ...(targets === undefined || targets.length === 0 ? {} : { targets }),
    ...(lead === undefined ? {} : { runtimeLead: { name: printable(text(lead.name, 'runtime lead')), ...(party === undefined ? {} : { party }) } }),
  }
}

function memberOf(raw: unknown): ChartMember {
  const given = asObject(raw)
  if (given.kind !== 'person' && given.kind !== 'agent') throw new MalformedAnswer('member kind')
  if (!Array.isArray(given.heads)) throw new MalformedAnswer('member heads')
  const unit = optionalText(given.unit, 'member unit')
  const reportsTo = optionalText(given.reportsTo, 'reports to')
  const team = optionalText(given.team, 'member team')
  if (given.role !== undefined && given.role !== 'member' && given.role !== 'answerer') throw new MalformedAnswer('member role')
  return {
    id: text(given.id, 'member id'),
    label: printable(text(given.label, 'member label')),
    kind: given.kind,
    ...(given.role === undefined ? {} : { role: given.role }),
    ...(unit === undefined ? {} : { unit }),
    ...(reportsTo === undefined ? {} : { reportsTo }),
    heads: given.heads.map((head) => text(head, 'member head')),
    ...(team === undefined ? {} : { team }),
  }
}

function seatOf(raw: unknown): ChartSeat {
  const given = asObject(raw)
  const unit = optionalText(given.unit, 'seat unit')
  return { id: text(given.id, 'seat id'), label: printable(text(given.label, 'seat label')), ...(unit === undefined ? {} : { unit }) }
}

/** The seats, when the node gives them: none given is not "no seats", so it stays left out. */
function seatsOf(raw: unknown, memberIds: ReadonlySet<string>, unitIds: ReadonlySet<string>): ChartSeat[] | undefined {
  if (raw === undefined) return undefined
  if (!Array.isArray(raw)) throw new MalformedAnswer('seats')
  const seats = raw.map(seatOf)
  const seatIds = onlyOnce(seats.map((seat) => seat.id), 'seat')
  if ([...seatIds].some((id) => memberIds.has(id))) throw new MalformedAnswer('seat id')
  if (seats.some((seat) => seat.unit !== undefined && !unitIds.has(seat.unit))) throw new MalformedAnswer('seat unit')
  return seats
}

/** Fails when two things of one list have the same id. */
function onlyOnce(ids: readonly string[], what: string): Set<string> {
  const seen = new Set<string>()
  for (const id of ids) {
    if (seen.has(id)) throw new MalformedAnswer(`${what} twice`)
    seen.add(id)
  }
  return seen
}

/**
 * Whether the node says this org is written in units (`shape` 2), which is when its chart of people and AI agents is the one to draw: an org in units is the one
 * whose definition has the AI agents and the heads the chart shows. A node that says no shape has not said so, and one that says a shape this client does not know
 * (a later release's) has not said so in words it reads: for both, the screens draw the chart of departments and teams.
 */
export const isInUnits = (chart: Pick<OrgChart, 'shape'>): boolean => chart.shape === 2

export function readOrgChart(raw: unknown): OrgChart {
  const given = asObject(raw)
  if (!Array.isArray(given.units)) throw new MalformedAnswer('units')
  if (!Array.isArray(given.members)) throw new MalformedAnswer('members')
  if (typeof given.version !== 'number' || !Number.isInteger(given.version) || given.version < 1) throw new MalformedAnswer('version')
  const shape = given.shape
  // A shape is a whole number from 1: one this client does not know (3 and later) is read and is not in units; anything that is not a shape at all is a failure.
  if (shape !== undefined && (typeof shape !== 'number' || !Number.isInteger(shape) || shape < 1)) throw new MalformedAnswer('shape')
  const kpis = readKpis(given.kpis)
  const units = given.units.map((unit) => unitOf(unit, kpis))
  const members = given.members.map(memberOf)
  const head = optionalText(given.head, 'org head')
  const viewer = optionalText(given.viewer, 'viewer')
  const memberIds = onlyOnce(members.map((member) => member.id), 'member')
  const unitIds = new Set<string>()
  for (const unit of units) {
    if (unitIds.has(unit.id)) throw new MalformedAnswer('unit twice')
    if (unit.parent !== undefined && !unitIds.has(unit.parent)) throw new MalformedAnswer('unit before its parent')
    if (unit.head !== undefined && !memberIds.has(unit.head)) throw new MalformedAnswer('unit head')
    unitIds.add(unit.id)
  }
  for (const member of members) {
    if (member.unit !== undefined && !unitIds.has(member.unit)) throw new MalformedAnswer('member unit')
    if (member.reportsTo !== undefined && (!memberIds.has(member.reportsTo) || member.reportsTo === member.id)) throw new MalformedAnswer('reports to')
    if (member.heads.some((unit) => !unitIds.has(unit))) throw new MalformedAnswer('member heads')
    // The team whose view says what they are doing is a unit that has a team; which one is the node's word, never worked out here.
    if (member.team !== undefined && units.find((unit) => unit.id === member.team)?.team === undefined) throw new MalformedAnswer('member team')
  }
  if (head !== undefined && !memberIds.has(head)) throw new MalformedAnswer('org head')
  // The viewer is the member the reader is, and a member who is a person: the node never names an agent, so one that does is not drawn as the owner.
  if (viewer !== undefined && members.find((member) => member.id === viewer)?.kind !== 'person') throw new MalformedAnswer('viewer')
  const seats = seatsOf(given.seats, memberIds, unitIds)
  return { org: text(given.org, 'org'), label: printable(text(given.label, 'org label')), version: given.version, ...(shape === undefined ? {} : { shape }), ...(head === undefined ? {} : { head }), ...(viewer === undefined ? {} : { viewer }), ...(kpis === undefined || kpis.length === 0 ? {} : { kpis }), units, members, ...(seats === undefined ? {} : { seats }) }
}
