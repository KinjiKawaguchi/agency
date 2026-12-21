import type { HeldApproval } from '../../../../bindings/HeldApproval'
import type { HeldApproved } from '../../../../bindings/HeldApproved'
import type { Signed } from '../../../../bindings/Signed'
import { MalformedAnswer } from '../malformedAnswer'
import { at } from '../routes'
import { checked, type Transport } from './transport'
import type { HeldTerms } from '../../rootchange/approval/terms'

export interface HeldApprovalCalls {
  /**
   * What the root's node holds of one waiting change, for this browser to approve it: the org's root, the newest version, the change and the least custody
   * that may approve it. The owner's alone; 403 for a kind no device approves, 404 for a change that no longer waits, 409 while approvals are off.
   */
  heldApprovalTerms: (org: string, id: string) => Promise<HeldTerms>
  /** Sends an approval of one held change; the root's node signs the change with the root key and answers the version it made. */
  approveHeld: (org: string, id: string, approval: Signed<HeldApproval>) => Promise<HeldApproved>
}

/** The version the root's node signed, as it said it. */
function readApproved(raw: unknown): HeldApproved {
  const given = typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : {}
  if (typeof given.org !== 'string' || typeof given.version !== 'number' || !Number.isSafeInteger(given.version) || given.version < 1) throw new MalformedAnswer('signed version')
  return { org: given.org, version: given.version }
}

// The calls only the held change's detail makes: they are fetched with it (`api.calls(heldApprovalCalls)`), not with the script every page loads.
export const heldApprovalCalls = ({ get, post }: Transport): HeldApprovalCalls => ({
  heldApprovalTerms: async (org, id) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/root-changes/{id}/approval', { org, id }))
    return checked((await import('../../rootchange/approval/terms')).readHeldTerms)(raw)
  },
  approveHeld: async (org, id, approval) => checked(readApproved)(await post<unknown>(at('POST /api/orgs/{org}/root-changes/{id}/approve', { org, id }), approval)),
})
