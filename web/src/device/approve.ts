import type { ApiClient } from '../api/client'
import type { DeviceList, DeviceRequest } from '../api/clientApi'
import { answerOf } from '../rootchange/changes'
import { addChangeFor, signChange } from './changes'
import { claimOf } from './custody'
import type { DeviceKey } from './deviceKey'
import { deviceIdIn, orgsLacking } from './enrollment'

/** What approving says when it cannot go on, and for a change the root's node holds, what to say of the wait. */
export interface ApprovalWords {
  accountUnknown: string
  claimsUnknown: string
  nowhereToAdd: string
  pending: string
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
  api: Pick<ApiClient, 'submitDeviceChange'>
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
  const orgs = orgsLacking(list, request.publicKey).flatMap((org) => {
    const signerId = deviceIdIn(list, deviceKey.publicKey, org)
    return signerId === undefined ? [] : [{ org, signerId }]
  })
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
