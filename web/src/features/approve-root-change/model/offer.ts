import type { Custody, Me } from '@/api/clientApi'
import { waitsForRoot } from '@/entities/device-key'
import type { HeldChange } from '@/entities/root-change'
import { leastCustodyFor } from './leastCustody'

/** Whether a device kept in `device` may approve what needs `needed`: a key in a file never approves. */
export const canApproveWith = (device: Custody, needed: Custody): boolean => device !== 'file' && !waitsForRoot(device, needed)

/**
 * What this browser can do with a held change: approve it here, or not, and why not. Approving is offered only toward a node that gives `rootApprovals` (a node that
 * takes approvals always gives it to its owner, an older one leaves it out), for a kind a device may approve, from a device of the change's org whose custody is enough.
 */
export type ApprovalOffer = 'offered' | 'off' | 'notApprovable' | 'needsHardware' | 'notAdded' | 'checking'

export function approvalOfferOf(me: Pick<Me, 'rootApprovals'>, change: Pick<HeldChange, 'kind' | 'custody'>, device: Custody | 'checking' | 'notAdded'): ApprovalOffer {
  if (!Array.isArray(me.rootApprovals)) return 'off'
  const needed = leastCustodyFor(change)
  if (needed === undefined) return 'notApprovable'
  if (device === 'checking' || device === 'notAdded') return device
  return canApproveWith(device, needed) ? 'offered' : 'needsHardware'
}
