// The outcomes and readings answers come from the node, so they are read once, here, before any screen sees them. A number
// that is not a finite number, a list that is not a list, or a day that is not a day refuses the whole answer (the
// client turns it into a 503, "could not answer"); a value this client does not know (a unit, a `goodWhen`, a state)
// does not: it is kept as unknown. Nothing is ever filled in: a missing number stays missing.
import { MalformedAnswer } from './malformedAnswer'
import { READING_STATES, type KpiInfo, type KpiSeries, type KpiUnit, type NumberEntry, type NumberOnDay, type FigureState, type Outcomes, type Reading, type ReadingStateName, type Readings, type TargetFigure, type UnitFigures, type UnitReadings } from './outcomesApi'

type Raw = Record<string, unknown>

const asObject = (value: unknown, what: string): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer(what)
  return value as Raw
}
const asList = (value: unknown, what: string): unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  return value
}

function text(value: unknown, what: string): string {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const DAY = /^\d{4}-\d{2}-\d{2}$/
function day(value: unknown, what: string): string {
  const found = text(value, what)
  // A day of the calendar: 2026-13-45 and 2026-02-30 have the shape but are not days, and would draw as an invalid date.
  const parsed = new Date(`${found}T00:00:00Z`)
  if (!DAY.test(found) || Number.isNaN(parsed.getTime()) || parsed.toISOString().slice(0, 10) !== found) throw new MalformedAnswer(what)
  return found
}

function figure(value: unknown, what: string): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) throw new MalformedAnswer(what)
  return value
}

const optional = <T>(value: unknown, read: (value: unknown) => T): T | undefined => (value === undefined || value === null ? undefined : read(value))

function numberOnDay(raw: unknown, what: string): NumberOnDay {
  const given = asObject(raw, what)
  const note = optional(given.note, (value) => text(value, `${what} note`))
  return { date: day(given.date, `${what} date`), value: figure(given.value, `${what} value`), ...(note === undefined ? {} : { note }) }
}

const UNITS: readonly KpiUnit[] = ['money', 'percent', 'count', 'ratio', 'seconds']

function kpi(raw: unknown): KpiInfo {
  const given = asObject(raw, 'KPI')
  const unit = UNITS.find((one) => one === given.unit) ?? 'unknown'
  const currency = unit === 'money' ? optional(given.currency, (value) => text(value, 'currency')) : undefined
  const goodWhen = given.goodWhen === 'higher' || given.goodWhen === 'lower' ? given.goodWhen : undefined
  return {
    id: text(given.id, 'KPI id'),
    label: text(given.label, 'KPI label'),
    kind: typeof given.kind === 'string' ? given.kind : '',
    unit,
    ...(currency === undefined ? {} : { currency }),
    ...(goodWhen === undefined ? {} : { goodWhen }),
  }
}

function series(raw: unknown): KpiSeries {
  const given = asObject(raw, 'series')
  const before = optional(given.before, (value) => numberOnDay(value, 'baseline'))
  return { kpi: kpi(given.kpi), points: asList(given.points, 'points').map((point) => numberOnDay(point, 'point')), ...(before === undefined ? {} : { before }), ...(given.unread === true ? { unread: true } : {}), ...uncounted(given.uncounted) }
}

/** A reason this client does not know says nothing. */
function uncounted(raw: unknown): Pick<KpiSeries, 'uncounted'> {
  const known = UNCOUNTED.find((one) => one === raw)
  return known === undefined ? {} : { uncounted: known }
}

const UNCOUNTED = ['nothingToCount', 'countedElsewhere', 'noTeamOrRepository', 'sharedRepository'] as const

export function readOutcomes(raw: unknown): Outcomes {
  const given = asObject(raw, 'answer')
  const days = figure(given.days, 'days')
  return { org: text(given.org, 'org'), days, from: day(given.from, 'from'), until: day(given.until, 'until'), generatedAt: text(given.generatedAt, 'time'), series: asList(given.series, 'series').map(series) } // shown-ok(period): the first day of a range
}

function reading(raw: unknown): Reading {
  const given = asObject(raw, 'reading')
  const state: ReadingStateName | 'unknown' = READING_STATES.find((one) => one === given.state) ?? 'unknown'
  const isReady = state === 'ready'
  const epicTitle = optional(given.epicTitle, (value) => text(value, 'epic title'))
  const shippedOn = optional(given.shippedOn, (value) => day(value, 'ship day'))
  const readableFrom = optional(given.readableFrom, (value) => day(value, 'readable day'))
  const points = optional(given.points, (value) => figure(value, 'points'))
  const needs = optional(given.needs, (value) => figure(value, 'needs'))
  // Numbers are the node's only in `ready`; in any other state a number that came with the reading is not drawn.
  const before = isReady ? optional(given.before, (value) => numberOnDay(value, 'before')) : undefined
  const after = isReady ? optional(given.after, (value) => numberOnDay(value, 'after')) : undefined
  const change = isReady ? optional(given.change, (value) => figure(value, 'change')) : undefined
  const changeRatio = isReady ? optional(given.changeRatio, (value) => figure(value, 'change ratio')) : undefined
  return {
    team: text(given.team, 'team'),
    epic: text(given.epic, 'epic'),
    kpi: text(given.kpi, 'KPI'),
    state,
    overlapping: isReady ? asList(given.overlapping, 'overlapping').map((one) => text(one, 'overlapping epic')) : [],
    ...(epicTitle === undefined ? {} : { epicTitle }),
    ...(shippedOn === undefined ? {} : { shippedOn }),
    ...(readableFrom === undefined ? {} : { readableFrom }),
    ...(points === undefined ? {} : { points }),
    ...(needs === undefined ? {} : { needs }),
    ...(before === undefined ? {} : { before }),
    ...(after === undefined ? {} : { after }),
    ...(change === undefined ? {} : { change }),
    ...(changeRatio === undefined ? {} : { changeRatio }),
  }
}

/** One entered number, as the node answers a write and lists a history. A source this client does not know is read as a connector of that name. */
export function readNumberEntry(raw: unknown): NumberEntry {
  const given = asObject(raw, 'number')
  const source = asObject(given.source, 'source')
  const note = optional(given.note, (value) => text(value, 'note'))
  return {
    kpi: text(given.kpi, 'KPI'),
    date: day(given.date, 'date'),
    value: figure(given.value, 'value'),
    source: source.kind === 'manual' ? { kind: 'manual' } : { kind: 'connector', name: typeof source.name === 'string' && source.name !== '' ? source.name : text(source.kind, 'source') },
    enteredAt: text(given.enteredAt, 'entry time'),
    enteredBy: text(given.enteredBy, 'entered by'),
    ...(note === undefined ? {} : { note }),
  }
}

export const readNumberHistory = (raw: unknown): NumberEntry[] => asList(raw, 'history').map(readNumberEntry)

export function readReadings(raw: unknown): Readings {
  const given = asObject(raw, 'answer')
  return { org: text(given.org, 'org'), generatedAt: text(given.generatedAt, 'time'), readings: asList(given.readings, 'readings').map(reading) }
}

const FIGURE_STATES: readonly FigureState[] = ['notLinked', 'noNumber', 'known']

function targetFigure(raw: unknown): TargetFigure {
  const given = asObject(raw, 'target reading')
  const figureState = FIGURE_STATES.find((one) => one === given.figure) ?? 'unknown'
  // As with a reading: numbers are the unit's only when the node says it has a figure.
  const isKnown = figureState === 'known'
  const first = isKnown ? optional(given.first, (value) => numberOnDay(value, 'first number')) : undefined
  const latest = isKnown ? optional(given.latest, (value) => numberOnDay(value, 'latest number')) : undefined
  return {
    kpi: text(given.kpi, 'KPI'),
    figure: figureState,
    points: isKnown ? asList(given.points, 'points').map((point) => numberOnDay(point, 'point')) : [],
    work: asList(given.work, 'work').map(reading),
    ...(first === undefined ? {} : { first }),
    ...(latest === undefined ? {} : { latest }),
    ...(given.unread === true ? { unread: true } : {}),
    ...uncounted(given.uncounted),
  }
}

function unitFigures(raw: unknown): UnitFigures {
  const given = asObject(raw, 'unit reading')
  return { unit: text(given.unit, 'unit'), targets: asList(given.targets, 'targets').map(targetFigure) }
}

export function readUnitReadings(raw: unknown): UnitReadings {
  const given = asObject(raw, 'answer')
  return { org: text(given.org, 'org'), generatedAt: text(given.generatedAt, 'time'), units: asList(given.units, 'units').map(unitFigures) }
}
