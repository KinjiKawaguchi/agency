import type { Custody, Me } from '../../api/clientApi'
import { waitsForRoot } from '../../device/custody'
import type { HeldChange } from '../../entities/root-change'

/**
 * The least custody of a device that may approve a change of this kind, as far as the kind alone says (the root's node's table, `rank_needed`, in docs/protocol.md "An
 * approval of a held change"): nothing for a kind no device approves or this page does not know. A removal or a rename needs at least the custody of the device it touches,
 * which only the root's node reads: it is offered to a browser, and the node's terms say what it needs before anything is signed. A weekly budget needs the hardware: only
 * one made lower is a browser's to approve, the kind does not say which it is, and the node's terms give the kind's custody while its signing asks for more.
 */
export function leastCustodyFor(change: Pick<HeldChange, 'kind' | 'custody'>): Custody | undefined {
  switch (change.kind) {
    case 'addMember':
    case 'claimSeat':
    case 'addDevice':
    case 'setUnitBudget':
    case 'clearUnitBudget':
      return 'hardware'
    case 'setTalkCustody':
      return change.custody?.includes('browser') === false ? 'browser' : 'hardware'
    case 'removeDevice':
    case 'renameDevice':
    case 'setAim':
    case 'clearAim':
    case 'setTarget':
    case 'clearTarget':
      return 'browser'
    default:
      return undefined
  }
}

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
