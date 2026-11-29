import type { Custody, DeviceList, DeviceRequest } from '../api/clientApi'
import { orgsLacking } from './enrollment'

/** Where this browser keeps its key: a non-extractable WebCrypto key, which the page says in its request to be added. */
export const THIS_BROWSER_CUSTODY: Custody = 'browser'

/** Keys ranked by where they are kept (docs/protocol.md, "Key custody"): a new key is added without the root's presence only by a key of at least its rank. */
const RANK: Record<Custody, number> = { hardware: 2, browser: 1, file: 0 }

/** Whether this page has a word for it: a node newer than the page may name a custody it does not. */
export const isCustody = (word: unknown): word is Custody => typeof word === 'string' && Object.hasOwn(RANK, word)

/** What a request says about where its device keeps its key: nothing, a custody this page knows, or a word it has none for (a node newer than the page). */
export type Claim = { status: 'none' } | { status: 'claims'; custody: Custody } | { status: 'unknown'; word: string }

/** The claim of a request, as it came over the wire: a claim is only the asking device's word, so nothing here is checked against anything. */
export function claimOf(request: Pick<DeviceRequest, 'custody'>): Claim {
  const word: unknown = request.custody
  if (word === undefined) return { status: 'none' }
  return isCustody(word) ? { status: 'claims', custody: word } : { status: 'unknown', word: String(word) }
}

/**
 * The custody an approving device signs into the change that adds the request's device: what the request claimed and no more, never
 * a higher one, because custody is decided by the approver's signature and the root's node holds the add when the approver ranks below
 * it. A request that says nothing, or says what this page has no word for, is added saying nothing, which counts as `file`.
 */
export function custodyToSign(claim: Claim): Custody | undefined {
  return claim.status === 'claims' ? claim.custody : undefined
}

/** A device that states no custody counts as `file`. */
export const custodyOf = (device: { custody?: Custody }): Custody => device.custody ?? 'file'

/** Whether the root's node holds an add of a key of this custody that a key of the other signed: the signer ranks below it. */
export const waitsForRoot = (signer: Custody, added: Custody): boolean => RANK[signer] < RANK[added]

/**
 * What approving the request from this device will meet in the orgs that lack the new device: the lowest custody this device has
 * in them while the request claims a higher one. It is what the node decides, said before the click so that the wait is not a surprise.
 */
export function holdFor(list: DeviceList, ownPublicKey: string, request: DeviceRequest): { signer: Custody; added: Custody } | undefined {
  const claim = claimOf(request)
  if (claim.status !== 'claims') return undefined
  const signers = list.orgs
    .filter((org) => orgsLacking(list, request.publicKey).includes(org.org))
    .flatMap((org) => org.devices.filter((device) => device.publicKey === ownPublicKey).map(custodyOf))
    .filter((signer) => waitsForRoot(signer, claim.custody))
  const lowest = signers.sort((a, b) => RANK[a] - RANK[b])[0]
  return lowest === undefined ? undefined : { signer: lowest, added: claim.custody }
}
