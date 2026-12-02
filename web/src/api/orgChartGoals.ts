// The KPIs and targets of the org chart answer. A target is the org's statement of where a KPI should be (docs/protocol.md, "A unit's targets"), so
// what a screen draws from one is exactly what the signed definition says: an answer that says a target in a way the protocol does not (a value that is
// not the one decimal text, a deadline that is not a day, a KPI the chart does not list, two targets for one KPI in a unit) is refused whole, since a
// half-drawn goal would state a figure the org did not.
import type { Kpi } from '../../../bindings/Kpi'
import type { Target } from '../../../bindings/Target'
import { printable } from '../shared/printable'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>

const asObject = (value: unknown, what: string): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer(what)
  return value as Raw
}

const text = (value: unknown, what: string): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const KINDS = ['business', 'product'] as const
const GOOD_WHEN = ['higher', 'lower'] as const
const UNITS = ['money', 'percent', 'count', 'ratio', 'seconds'] as const
/** An optional `-`, 1 to 15 digits with no leading zero, and an optional `.` with 1 to 6 digits that do not end in `0` (`-0` is no figure). */
const DECIMAL = /^(?!-0$)-?(?:0|[1-9]\d{0,14})(?:\.\d{0,5}[1-9])?$/
const DAY = /^\d{4}-\d{2}-\d{2}$/

function day(value: unknown, what: string): string {
  const found = text(value, what)
  const parsed = new Date(`${found}T00:00:00Z`)
  // 2027-02-30 has the shape of a day and is not one.
  if (!DAY.test(found) || Number.isNaN(parsed.getTime()) || parsed.toISOString().slice(0, 10) !== found) throw new MalformedAnswer(what)
  return found
}

function kpiOf(raw: unknown): Kpi {
  const given = asObject(raw, 'KPI')
  const base = { id: text(given.id, 'KPI id'), label: printable(text(given.label, 'KPI label')) }
  const kind = KINDS.find((one) => one === given.kind)
  const goodWhen = GOOD_WHEN.find((one) => one === given.goodWhen)
  if (kind === undefined) throw new MalformedAnswer('KPI kind')
  if (goodWhen === undefined) throw new MalformedAnswer('KPI goodWhen')
  const shared = { ...base, kind, goodWhen }
  const unit = UNITS.find((one) => one === given.unit)
  if (unit === undefined) throw new MalformedAnswer('KPI unit')
  if (unit !== 'money') return { ...shared, unit }
  return { ...shared, unit, currency: text(given.currency, 'KPI currency') }
}

/** The KPIs the chart lists, each once; none when it lists none. */
export function readKpis(raw: unknown): Kpi[] | undefined {
  if (raw === undefined) return undefined
  if (!Array.isArray(raw)) throw new MalformedAnswer('kpis')
  const kpis = raw.map(kpiOf)
  if (new Set(kpis.map((kpi) => kpi.id)).size !== kpis.length) throw new MalformedAnswer('KPI twice')
  return kpis
}

function targetOf(raw: unknown, kpis: readonly Kpi[]): Target {
  const given = asObject(raw, 'target')
  const kpi = text(given.kpi, 'target KPI')
  if (!kpis.some((one) => one.id === kpi)) throw new MalformedAnswer('target KPI')
  const value = text(given.value, 'target value')
  if (!DECIMAL.test(value)) throw new MalformedAnswer('target value')
  return { kpi, value, by: day(given.by, 'target deadline') }
}

/** The targets of one unit, at most one for a KPI, in the order the definition has them; none when it has none. */
export function readTargets(raw: unknown, kpis: readonly Kpi[] | undefined): Target[] | undefined {
  if (raw === undefined) return undefined
  if (!Array.isArray(raw)) throw new MalformedAnswer('targets')
  const targets = raw.map((target) => targetOf(target, kpis ?? [] /* stand-in-ok(optional): a chart that lists no KPI has no target a KPI could be named by, so a target there names an unlisted KPI and is refused */))
  if (new Set(targets.map((target) => target.kpi)).size !== targets.length) throw new MalformedAnswer('target twice')
  return targets
}
