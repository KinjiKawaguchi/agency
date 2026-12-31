import type { DeviceChangeCalls } from '@/api/calls/deviceChanges'
import type { DeviceList, DeviceRequest } from '@/api/clientApi'
import { answerOf } from './changeAnswer'
import { addChangeFor, signChange } from './changes'
import { claimOf } from '@/device/custody'
import type { DeviceKey } from '@/device/deviceKey'
import { deviceIdIn, orgsLacking } from '@/device/enrollment'

/** What approving says when it cannot go on, and for a change the root's node holds, what to say of the wait. */
export interface ApprovalWords {
  accountUnknown: string
  claimsUnknown: string
  nowhereToAdd: string
  pending: string
}

/** What approving a request from this device does: the orgs it adds the device to (those that lack the key and that this device belongs to), and the orgs that wait after it, for a device of theirs. */
export function approvalPlanOf(list: DeviceList, request: DeviceRequest, signerKey: string): { adds: Array<{ org: string; signerId: string }>; waits: string[] } {
  const lacking = orgsLacking(list, request.publicKey)
  const adds = lacking.flatMap((org) => {
    const signerId = deviceIdIn(list, signerKey, org)
    return signerId === undefined ? [] : [{ org, signerId }]
  })
  return { adds, waits: lacking.filter((org) => !adds.some((one) => one.org === org)) }
}

/**
 * Approves a device that asked to be added, from this device: the new device is added to every org that lacks it (each org holds its own list of
 * devices, and only an org that holds this device's key accepts its signature). Returns what is still waiting, one line for each org whose root's
 * node holds the change or answers something else than done; `onWaiting` gets the lines as they come, so that a later org's failure does not take
 * away what the root's node already holds.
 *
 * A request that names a custody this page has no word for is never approved, and nothing is signed: the page does not guess at what it
 * cannot say, whoever calls this and whatever the screen shows.
 */
export async function approveRequest(input: {
  api: Pick<DeviceChangeCalls, 'submitDeviceChange'>
  request: DeviceRequest
  deviceKey: DeviceKey
  list: DeviceList
  account: string | undefined
  words: ApprovalWords
  onWaiting: (waiting: readonly string[]) => void
}): Promise<string[]> {
  const { api, request, deviceKey, list, account, words, onWaiting } = input
  if (account === undefined) throw new Error(words.accountUnknown)
  if (claimOf(request).status === 'unknown') throw new Error(words.claimsUnknown)
  const orgs = approvalPlanOf(list, request, deviceKey.publicKey).adds
  if (orgs.length === 0) throw new Error(words.nowhereToAdd)
  const waiting: string[] = []
  for (const { org, signerId } of orgs) {
    const result = await api.submitDeviceChange(await signChange(deviceKey, signerId, addChangeFor(request, org, account, new Date())))
    const answer = answerOf(result)
    if (answer.status === 'done') continue
    waiting.push(answer.status === 'pending' ? words.pending : answer.message)
    onWaiting([...waiting])
  }
  return waiting
}
