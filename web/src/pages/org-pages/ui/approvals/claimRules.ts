// What the pages of the members and of the approvals decide about a waiting claim, apart from drawing it.
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { RootChangeRef } from '@/api/clientApi'
import { ApiError } from '@/api/errors'
import type { Messages } from '@/i18n/en'
import '@/i18n/areas/members'

/**
 * Whether a held change is the confirmation of `claim`: of its seat, and of the key its person sent, since a confirmation held for an earlier person stays when that claim goes.
 * The held change names the key by its device id, `d-` and the pairing code without dashes.
 */
export const isConfirmationOf = (change: RootChangeRef, claim: WaitingClaim): boolean =>
  change.org === claim.org && change.kind === 'claimSeat' && change.member === claim.seat && change.device === `d-${claim.pairingCode.replaceAll('-', '')}`

/** What the owner's answer is kept under: the claim and the code it was sent with, so that it never stands for the next person on the seat. */
export const answerKey = (claim: WaitingClaim): string => `${claim.id}/${claim.pairingCode}`

/** The words for a link the node did not make: its refusal of the address by its code, and otherwise that it could not be made. */
export function linkFailureText(t: Messages, error: unknown): string {
  const code = error instanceof ApiError ? error.code : undefined
  if (code === 'claimEmailIsOwner' || code === 'claimEmailIsGuest') return t.app.writeRefusal[code]
  return code === 'invalid' ? t.members.link.emailInvalid : t.members.link.failed
}
