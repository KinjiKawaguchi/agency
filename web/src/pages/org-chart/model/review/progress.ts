import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { DraftAsked } from '../../../../../../bindings/DraftAsked'
import type { DraftApproved } from '../../../../../../bindings/DraftApproved'
import type { RootApproval } from '../../../../../../bindings/RootApproval'
import type { draftCalls } from '@/api/calls/orgDraft'
import { ApiError } from '@/api/errors'
import { digestOf, resultOf, sameBase } from './verify'

export type Progress = {
  step: 'waiting' | 'signed' | 'notAllowed' | 'failed' | 'outdated' | 'mismatch' | 'unknown'
  message?: string
  again?: string
  error?: unknown
}

export function response(approval: RootApproval, machine: string | undefined, result: DraftAsked | DraftApproved): Progress {
  const step = resultOf(approval, machine, result)
  if ('state' in result && step === 'failed' && result.message) return { step, message: result.message }
  if ('state' in result && step === 'notAllowed' && result.askAgainAt) return { step, again: result.askAgainAt }
  return { step }
}

/** Only the status read is repeated. A missing prompt after a restart requires the whole new version to agree. */
export async function poll(calls: ReturnType<typeof draftCalls>, base: DraftBase, approval: RootApproval, signal: AbortSignal): Promise<Progress> {
  try {
    const result = await calls.draftAsked(approval.org, approval.once, signal)
    return response(approval, base.presence?.machine, result)
  } catch (error) {
    if (!(error instanceof ApiError) || error.status !== 404) throw error
    const current = await calls.draftBase(approval.org, signal, true)
    if (await digestOf(current.definition) === approval.draft) return { step: 'signed' }
    return { step: sameBase(base, current) ? 'failed' : 'outdated' }
  }
}
