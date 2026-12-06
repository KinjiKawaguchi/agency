import type { PendingRootAnswer } from '../../../../../bindings/PendingRootAnswer'
import type { TargetChanged } from '../../../../../bindings/TargetChanged'
import type { TargetClearInput } from '../../../../../bindings/TargetClearInput'
import type { TargetInput } from '../../../../../bindings/TargetInput'
import { checked } from '../../../api/calls/transport'
import type { Transport } from '../../../api/calls/transport'
import { MalformedAnswer } from '../../../api/malformedAnswer'
import { at } from '../../../api/routes'

/** What the node answers a change of a target: held for the owner's signature (202), or signed at once by the root's key (200). */
export type TargetChangeAnswer = { kind: 'held'; data: PendingRootAnswer } | { kind: 'changed'; data: TargetChanged }

/** A held change and a signed one are distinct answers; the first is never read as a change that was made. */
export function readTargetChange(raw: unknown, org: string, unit: string): TargetChangeAnswer {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) throw new MalformedAnswer('target change object')
  const value = raw as Record<string, unknown>
  if ('pending' in value) {
    if (typeof value.pending !== 'string' || value.pending === '' || typeof value.message !== 'string' || value.message === '' || 'version' in value) throw new MalformedAnswer('held target change')
    return { kind: 'held', data: { pending: value.pending, message: value.message } }
  }
  if (value.org !== org || value.unit !== unit || !Number.isSafeInteger(value.version) || (value.version as number) < 0) throw new MalformedAnswer('signed target change')
  return { kind: 'changed', data: { org, unit, version: value.version as number } }
}

export const targetChangeCalls = ({ post }: Transport) => ({
  set: async (org: string, unit: string, input: TargetInput) => checked((raw: unknown) => readTargetChange(raw, org, unit))(await post(at('POST /api/orgs/{org}/units/{unit}/targets', { org, unit }), input)),
  clear: async (org: string, unit: string, input: TargetClearInput) => checked((raw: unknown) => readTargetChange(raw, org, unit))(await post(at('POST /api/orgs/{org}/units/{unit}/targets/clear', { org, unit }), input)),
})

/** What a sheet sends: a target for a KPI, or the removal of the unit's target for it. */
export type TargetRequest = { kind: 'set'; input: TargetInput } | { kind: 'clear'; input: TargetClearInput }
