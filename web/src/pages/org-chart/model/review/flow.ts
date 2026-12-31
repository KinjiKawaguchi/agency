import type { DraftApprovalTerms } from '../../../../../../bindings/DraftApprovalTerms'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { RootApproval } from '../../../../../../bindings/RootApproval'
import type { draftCalls } from '@/api/calls/orgDraft'
import { ApiError } from '@/api/errors'
import type { DeviceKey } from '@/device/deviceKey'
import { signDocument } from '@/device/signing'
import { timestampOf } from '@/device/time'
import { newOnce } from '@/features/approve-root-change'
import { draftOrg, type OrgChange, type OrgDraft } from '../draft'
import { response, type Progress } from './progress'
import { approvalOf, checkTerms, sameBase, type Check } from './verify'

export interface ReviewInput {
  base: DraftBase
  changes: readonly OrgChange[]
  canWait: boolean
}

type Device = { id: string; key: DeviceKey }
export interface Channel {
  calls: ReturnType<typeof draftCalls>
  device: () => Promise<Device | undefined>
  signal: AbortSignal
}

export interface Offer {
  draft: OrgDraft
  terms: DraftApprovalTerms
  device?: string
  publicKey?: string
}

export type Outcome = {
  step: Check | Progress['step'] | 'reading' | 'sending' | 'noKey' | 'clockBehind'
  offer?: Offer
  error?: unknown
  message?: string
  again?: string
  approval?: RootApproval
}

/** The transport marks old hidden characters with display-only substitutions. Never send its extra fields back in a definition. */
function hasReplacements(value: unknown): boolean {
  if (!value || typeof value !== 'object') return false
  return ('asGiven' in value && typeof value.asGiven === 'object') || Object.values(value).some(hasReplacements)
}

/** Rebuild from the exact ordered changes still shown, independently of what the offer contains. */
function sameReview({ base, changes }: ReviewInput, { draft }: Offer): boolean {
  try {
    const shown = draftOrg(base, changes, draft.definition.at)
    return JSON.stringify(shown) === JSON.stringify(draft) && !hasReplacements(shown.definition)
  } catch {
    return false
  }
}

/** A read of the base must finish before the root node even receives a draft to word. */
export async function review({ base, changes, canWait }: ReviewInput, { calls, device, signal }: Channel): Promise<Outcome> {
  const org = base.definition.org
  if (hasReplacements(base.definition)) return { step: 'mismatch' }
  const current = await calls.draftBase(org, signal, canWait)
  signal.throwIfAborted()
  if (!sameBase(base, current)) return { step: 'outdated' }
  if (base.presence?.machine !== current.presence?.machine) return { step: 'mismatch' }
  const now = new Date()
  if (now.getTime() < Date.parse(current.definition.at)) return { step: 'clockBehind' }
  const draft = draftOrg(base, changes, timestampOf(now))
  const terms = await calls.draftTerms(org, draft.definition, canWait)
  const offer = { draft, terms }
  const step = await checkTerms(current, draft, terms, canWait)
  if (step !== 'ready') return { step, offer }
  const key = await device()
  return key ? { step, offer: { ...offer, device: key.id, publicKey: key.key.publicKey } } : { step: 'noKey', offer }
}

/** Called only by the confirmation button, once. Never replay an approval after a refusal or a lost response. */
export async function confirmReview(input: ReviewInput, offer: Offer, channel: Channel): Promise<Outcome> {
  const { base, canWait } = input
  if (!sameReview(input, offer)) return { step: 'mismatch' }
  const { calls, signal } = channel
  const { terms, draft } = offer
  const device = await channel.device()
  if (!device || device.id !== offer.device || device.key.publicKey !== offer.publicKey) return { step: 'noKey' }
  const current = await calls.draftBase(base.definition.org, signal, canWait)
  if (!sameBase(base, current)) return { step: 'outdated' }
  const step = await checkTerms(current, draft, terms, canWait)
  if (step !== 'ready') return { step }
  const now = new Date()
  if (now.getTime() < Date.parse(current.definition.at)) return { step: 'clockBehind' }
  const approval = await approvalOf(terms, device.id, now, newOnce())
  signal.throwIfAborted()
  const signed = await signDocument(device.key, 'root-approval', approval, approval.device)
  signal.throwIfAborted()
  try {
    const result = await calls.approveDraft(terms.org, { draft: draft.definition, approval: signed }, canWait)
    return { ...response(approval, terms.presence?.machine, result), approval }
  } catch (error) {
    if (error instanceof ApiError && error.status >= 400 && error.status < 500 && error.status !== 408) {
      return { step: 'failed', error, approval }
    }
    return { step: 'unknown', error, approval }
  }
}
