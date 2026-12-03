import type { UnitBudgetChanged } from '../../../../../bindings/UnitBudgetChanged'
import type { UnitBudgetHeld } from '../../../../../bindings/UnitBudgetHeld'
import type { UnitBudgetInput } from '../../../../../bindings/UnitBudgetInput'
import { checked } from '../../../api/calls/transport'
import type { Transport } from '../../../api/calls/transport'
import { MalformedAnswer } from '../../../api/malformedAnswer'
import { at } from '../../../api/routes'

export type BudgetChangeAnswer = { kind: 'held'; data: UnitBudgetHeld } | { kind: 'changed'; data: UnitBudgetChanged }

/** A held change and a signed definition are distinct; neither supplies a replacement budget reading. */
export function readBudgetChange(raw: unknown, org: string, unit: string): BudgetChangeAnswer {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) throw new MalformedAnswer('budget change object')
  const value = raw as Record<string, unknown>
  if (!Array.isArray(value.exceeded) || value.exceeded.some(id => typeof id !== 'string' || id === '')) throw new MalformedAnswer('budget change exceeded units')
  const exceeded = value.exceeded as string[]
  if ('pending' in value) {
    if (typeof value.pending !== 'string' || value.pending === '' || typeof value.message !== 'string' || value.message === '' || 'version' in value) throw new MalformedAnswer('held budget change')
    return { kind: 'held', data: { pending: value.pending, message: value.message, exceeded } }
  }
  if (value.org !== org || value.unit !== unit || typeof value.version !== 'number' || !Number.isSafeInteger(value.version) || value.version < 0) throw new MalformedAnswer('signed budget change')
  return { kind: 'changed', data: { org, unit, version: value.version, exceeded } }
}

export const budgetChangeCalls = ({ post }: Transport) => ({
  set: async (org: string, unit: string, input: UnitBudgetInput) => checked((raw: unknown) => readBudgetChange(raw, org, unit))(await post(at('POST /api/orgs/{org}/units/{unit}/budget', { org, unit }), input)),
  clear: async (org: string, unit: string) => checked((raw: unknown) => readBudgetChange(raw, org, unit))(await post(at('POST /api/orgs/{org}/units/{unit}/budget/clear', { org, unit }), {})),
})

/** The empty draft is not zero, and exponential or fractional notation is not a whole-dollar input. */
export function budgetAmount(draft: string): number | undefined {
  if (!/^\d+$/.test(draft)) return undefined
  const value = Number(draft)
  return Number.isSafeInteger(value) ? value : undefined
}
