import type { HeldApproval } from '../../../../../bindings/HeldApproval'
import type { Signed } from '../../../../../bindings/Signed'
import type { RootChangeRef } from '@/api/clientApi'
import { toHex } from '../../../device/bytes'
import { canonicalJson, type Json } from '../../../device/canonical'
import { signDocument, type Signer } from '../../../device/signing'
import { timestampOf } from '../../../device/time'
import type { HeldTerms } from '@/api/heldTerms'

/** How long an approval is good for: the root's node refuses one that lives longer than 10 minutes (`MOST_APPROVAL_SECONDS`). */
export const APPROVAL_LIFE_MS = 10 * 60_000

const encoder = new TextEncoder()

/** The canonical text a held change is digested from: its fields as the node gives them, without its English words and when it came (`held_change_text`). */
export function heldChangeText(change: RootChangeRef): string {
  const { what: _what, receivedAt: _receivedAt, ...fields } = change
  return canonicalJson(fields as Json)
}

/** The hex SHA-256 of the held change's canonical text (`held_change_digest`), computed here from the fields the sheet shows, never taken from anyone. */
export async function heldChangeDigest(change: RootChangeRef): Promise<string> {
  return toHex(new Uint8Array(await crypto.subtle.digest('SHA-256', encoder.encode(heldChangeText(change)))))
}

/** 16 random bytes as 32 lowercase hex characters: the node takes an approval once. */
export const newOnce = (): string => toHex(crypto.getRandomValues(new Uint8Array(16)))

/** The approval of the change in `terms` by this browser's device, made `now`, ending 10 minutes later. */
export async function heldApprovalOf(terms: HeldTerms, device: string, now: Date, once: string): Promise<HeldApproval> {
  return {
    org: terms.org,
    root: terms.root,
    account: terms.account,
    device,
    handle: terms.change.id,
    change: await heldChangeDigest(terms.change),
    after: terms.after,
    afterDigest: terms.afterDigest,
    once,
    at: timestampOf(now),
    ends: timestampOf(new Date(now.getTime() + APPROVAL_LIFE_MS)),
  }
}

/** Signs the approval with the device's key under its own kind line, so that it is no decision, device change or approval of a draft. */
export const signHeldApproval = (signer: Signer, approval: HeldApproval): Promise<Signed<HeldApproval>> => signDocument(signer, 'held-approval', approval, approval.device)
