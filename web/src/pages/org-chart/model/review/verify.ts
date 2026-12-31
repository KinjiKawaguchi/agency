import type { DraftApprovalTerms } from '../../../../../../bindings/DraftApprovalTerms'
import type { DraftApproved } from '../../../../../../bindings/DraftApproved'
import type { DraftAsked } from '../../../../../../bindings/DraftAsked'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { RootApproval } from '../../../../../../bindings/RootApproval'
import { toHex } from '@/shared/public-key'
import { timestampOf } from '@/shared/signed-text'
import { APPROVAL_LIFE_MS } from '@/features/approve-root-change'
import type { OrgDraft } from '../draft'
import { canonical, matchWords } from './words'

export async function digestOf(value: unknown): Promise<string> {
  const bytes = new TextEncoder().encode(canonical(value))
  return toHex(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)))
}

export const draftCode = (digest: string) => `${digest.slice(0, 4)}-${digest.slice(4, 8)}-${digest.slice(8, 12)}`

export function sameBase(base: DraftBase, current: DraftBase): boolean {
  return current.digest === base.digest && /^[0-9a-f]{64}$/.test(base.digest) &&
    canonical(current.definition) === canonical(base.definition)
}

export type Check = 'mismatch' | 'hardware' | 'busy' | 'ready'

/** The root node specifies the minimum custody. The browser never claims to hold a hardware key. */
export async function checkTerms(base: DraftBase, draft: OrgDraft, terms: DraftApprovalTerms, canWait: boolean): Promise<Check> {
  const { definition, presence } = base
  if (!definition.root.account || !definition.root.publicKey || !/^[0-9a-f]{64}$/.test(base.digest)
    || definition.org !== terms.org || definition.root.publicKey !== terms.root || definition.root.account !== terms.account
    || definition.version !== terms.after || base.digest !== terms.afterDigest || presence?.machine !== terms.presence?.machine
    || (presence && (!canWait || !presence.machine.trim())) || !matchWords(base, draft, terms.words)
    || await digestOf(draft.definition) !== terms.draft) return 'mismatch'
  if (terms.custody === 'hardware') return 'hardware'
  if (terms.custody !== 'browser') return 'mismatch'
  if (presence && (presence.prompt !== 'ready' || presence.askAgainAt !== undefined
    || terms.presence?.prompt !== 'ready' || terms.presence.askAgainAt !== undefined)) return 'busy'
  return 'ready'
}

/** Use only the draft and words just checked, including the order of every line. */
export async function approvalOf(terms: DraftApprovalTerms, device: string, now: Date, once: string): Promise<RootApproval> {
  const { org, root, account, after, afterDigest, draft } = terms
  return {
    org, root, account, device, after, afterDigest, draft, words: await digestOf(terms.words), once,
    at: timestampOf(now), ends: timestampOf(new Date(now.getTime() + APPROVAL_LIFE_MS)),
  }
}

export function resultOf(approval: RootApproval, machine: string | undefined, result: DraftApproved | DraftAsked) {
  if (result.org !== approval.org) return 'mismatch'
  if (!('state' in result)) return machine === undefined && result.version === approval.after + 1 ? 'signed' : 'mismatch'
  if (machine === undefined || result.machine !== machine || result.once !== approval.once || result.code !== draftCode(approval.draft)) return 'mismatch'
  if (result.state === 'signed') return result.version === approval.after + 1 ? 'signed' : 'mismatch'
  if (result.version !== undefined) return 'mismatch'
  switch (result.state) {
    case 'waiting':
    case 'notAllowed':
    case 'failed':
    case 'outdated':
      return result.state
    default: return 'mismatch'
  }
}
