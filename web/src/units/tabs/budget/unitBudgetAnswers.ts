import type { UnitBudget, UnitBudgets } from '../../../api/clientApi'
import { MalformedAnswer } from '../../../api/malformedAnswer'

type Raw = Record<string, unknown>
const object = (value: unknown): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer('unit budget object')
  return value as Raw
}
const text = (value: unknown): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer('unit budget text')
  return value
}
const amount = (value: unknown, whole = false): number => {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 0 || (whole && !Number.isSafeInteger(value))) throw new MalformedAnswer('unit budget amount')
  return value
}
const flag = (value: unknown): true | undefined => {
  if (value === undefined) return undefined
  if (value !== true) throw new MalformedAnswer('unit budget flag')
  return true
}

function row(value: unknown, total: boolean): UnitBudget {
  const raw = object(value)
  const unit = raw.unit === undefined ? undefined : text(raw.unit)
  const capUsd = raw.capUsd === undefined ? undefined : amount(raw.capUsd, true)
  const givenUsd = raw.givenUsd === undefined ? undefined : amount(raw.givenUsd, true)
  const partial = flag(raw.partial)
  const exceeded = flag(raw.exceeded)
  if (total ? unit !== undefined || givenUsd !== undefined || exceeded !== undefined : unit === undefined) throw new MalformedAnswer('unit budget identity')
  if ((capUsd === undefined) !== (raw.state === undefined)) throw new MalformedAnswer('unit budget state without cap')
  if (raw.state !== undefined && raw.state !== 'ok' && raw.state !== 'warning' && raw.state !== 'over') throw new MalformedAnswer('unit budget state')
  if ((exceeded === true) !== (capUsd !== undefined && givenUsd !== undefined && givenUsd > capUsd)) throw new MalformedAnswer('unit budget split')
  return {
    spentUsd: amount(raw.spentUsd),
    ...(unit === undefined ? {} : { unit }), ...(capUsd === undefined ? {} : { capUsd }),
    ...(raw.state === undefined ? {} : { state: raw.state }), ...(givenUsd === undefined ? {} : { givenUsd }),
    ...(partial === undefined ? {} : { partial }), ...(exceeded === undefined ? {} : { exceeded }),
  }
}

/** Preserve the node's week, state and partial amounts; absence is never a zero budget. */
export function readUnitBudgets(value: unknown, org: string): UnitBudgets {
  const raw = object(value)
  if (raw.org !== org) throw new MalformedAnswer('unit budget org')
  const weekStart = text(raw.weekStart)
  if (!/^\d{4}-\d{2}-\d{2}$/.test(weekStart) || !Number.isFinite(Date.parse(weekStart)) || new Date(weekStart).toISOString().slice(0, 10) !== weekStart) throw new MalformedAnswer('unit budget week')
  const generatedAt = text(raw.generatedAt)
  if (!Number.isFinite(Date.parse(generatedAt))) throw new MalformedAnswer('unit budget time')
  if (!Array.isArray(raw.units)) throw new MalformedAnswer('unit budget rows')
  const units = raw.units.map(value => row(value, false))
  if (new Set(units.map(one => one.unit)).size !== units.length) throw new MalformedAnswer('unit budget identity twice')
  return { org, weekStart, generatedAt, total: row(raw.total, true), units }
}
