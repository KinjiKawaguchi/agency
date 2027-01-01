// The approval of a held change, as the root's node takes it (docs/protocol.md, "An approval of a held change"): the terms of one change, and an approval of it signed by a
// device of the org. It checks what the real node checks that a client could get wrong (the kind line, the device, the digest of the change, the version it follows, the
// handle, the custody, once), so that the page's signing is exercised end to end; the node's own table and its proofs are the Rust crates'.
import type { HeldApproval } from '../../../bindings/HeldApproval'
import type { HeldApprovalUsed } from '../../../bindings/HeldApprovalUsed'
import type { Custody, RootChangeKind } from '../api/clientApi.ts'
import { custodyOf, waitsForRoot } from '../entities/device-key/model/custody.ts'
import { heldChangeDigest } from '../features/approve-root-change/model/heldApproval.ts'
import { leastCustodyFor } from '../features/approve-root-change/model/leastCustody.ts'
import type { HeldChange } from '../entities/root-change/index.ts'
import type { MockDevices } from './devices.ts'
import { failure, json } from './features/feature.ts'

/** The root key of the mock org and the digest of its newest version: the node's, never the page's. */
export const MOCK_ROOT_KEY = '6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw='
const DIGEST_OF = (version: number): string => version.toString(16).padStart(64, '0')

const PATH = /^\/api\/orgs\/([^/]+)\/root-changes\/([^/]+)\/(approval|approve)$/

export interface MockHeldApprovals {
  /** The answer to a request of the two routes, or nothing for another path. */
  handle: (request: Request, url: URL, readWrite: (request: Request) => Promise<Response | { body: unknown }>) => Promise<Response | undefined>
  /** What `/api/me` adds for the owner: `rootApprovals`, the changes signed on an approval. */
  meFields: () => { rootApprovals: HeldApprovalUsed[] }
}

/** The approvals of a node that takes them, over the changes it holds (`changes`, which it takes one out of when it signs it). */
export function createMockHeldApprovals(input: { account: string; devices: MockDevices; changes: () => readonly HeldChange[]; drop: (id: string) => void; refuseWith?: { status: number; message: string } }): MockHeldApprovals {
  let version = 2
  let used: readonly HeldApprovalUsed[] = []
  let spent = new Set<string>()

  const waiting = (org: string, id: string): HeldChange | undefined => input.changes().find((one) => one.org === org && one.id === id)
  const termsOf = (change: HeldChange, custody: Custody) => ({ org: change.org, root: MOCK_ROOT_KEY, account: input.account, after: version, afterDigest: DIGEST_OF(version), custody, change })

  const approve = async (org: string, change: HeldChange, needed: Custody, body: unknown): Promise<Response> => {
    const signer = await input.devices.signerOf(org, 'held-approval', body)
    const approval = (body as { body?: HeldApproval } | null)?.body
    if (signer === undefined || approval === undefined) return failure(401, 'The approval does not verify for a device of this organization.')
    if (approval.device !== signer.id || approval.org !== org || approval.account !== input.account || approval.root !== MOCK_ROOT_KEY) return failure(401, 'The approval names another device, org or root.')
    if (approval.handle !== change.id || approval.change !== (await heldChangeDigest(change as Parameters<typeof heldChangeDigest>[0]))) return failure(401, 'The approval names another change.')
    if (approval.after !== version || approval.afterDigest !== DIGEST_OF(version)) return failure(401, 'Another version was signed since this approval was made.')
    if (custodyOf(signer) === 'file' || waitsForRoot(custodyOf(signer), needed)) return failure(403, 'This device’s key is kept below what this change needs.')
    if (spent.has(approval.once)) return failure(409, 'This approval was used already.')
    spent = new Set([...spent, approval.once])
    version += 1
    used = [...used, { org, id: change.id, device: signer.id, version, kind: change.kind as RootChangeKind, what: change.what ?? '' }]
    input.drop(change.id)
    return json({ org, version })
  }

  const handle: MockHeldApprovals['handle'] = async (request, url, readWrite) => {
    const match = PATH.exec(url.pathname)
    if (match === null) return undefined
    const [org, id] = [decodeURIComponent(match[1] ?? ''), decodeURIComponent(match[2] ?? '')]
    const change = waiting(org, id)
    if (change === undefined) return failure(404, 'No change with that handle waits.')
    const needed = leastCustodyFor(change)
    if (needed === undefined) return failure(403, 'No device approves this kind of change.')
    if (input.refuseWith !== undefined) return failure(input.refuseWith.status, input.refuseWith.message)
    if (request.method === 'GET' && match[3] === 'approval') return json(termsOf(change, needed))
    if (request.method !== 'POST' || match[3] !== 'approve') return failure(405, 'Not allowed.')
    const write = await readWrite(request)
    return write instanceof Response ? write : approve(org, change, needed, write.body)
  }

  return { handle, meFields: () => ({ rootApprovals: [...used] }) }
}
