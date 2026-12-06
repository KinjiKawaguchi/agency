import type { Custody, DeviceList, DeviceRequest } from '../api/clientApi'

/**
 * `enrolled`: the key is a device of some org of the account (`deviceId` is the first it is listed under). `lacking` are the orgs that do not hold it yet, and `request` is its
 * request to be added to them, when it asked.
 */
export type Enrollment = { status: 'enrolled'; deviceId: string; lacking: readonly string[]; request: DeviceRequest | undefined } | { status: 'pending'; request: DeviceRequest } | { status: 'none' }

/** Whether this device's key is among the account's devices (and in which orgs it is not yet), or waits to be added, or has not asked. */
export function enrollmentOf(publicKey: string, list: DeviceList): Enrollment {
  const request = list.requests.find((one) => one.publicKey === publicKey)
  for (const org of list.orgs) {
    const device = org.devices.find((one) => one.publicKey === publicKey)
    if (device !== undefined) return { status: 'enrolled', deviceId: device.id, lacking: orgsLacking(list, publicKey), request }
  }
  return request === undefined ? { status: 'none' } : { status: 'pending', request }
}

/** The device id this key has in `org`, when it was added there: only then does the org accept its signatures. */
export const deviceIdIn = (list: DeviceList, publicKey: string, org: string): string | undefined =>
  list.orgs.find((one) => one.org === org)?.devices.find((one) => one.publicKey === publicKey)?.id

/**
 * Where this key is kept, as the device that added it said, in `org`: `file` for a device that said nothing (one added before custody existed, or by a client that does not say
 * it yet). Nothing for a key the org does not hold.
 */
export const custodyIn = (list: DeviceList, publicKey: string, org: string): Custody | undefined => {
  const device = list.orgs.find((one) => one.org === org)?.devices.find((one) => one.publicKey === publicKey)
  return device === undefined ? undefined : (device.custody ?? 'file')
}

/** The orgs that do not yet hold this key: the new device is added to each of them. */
export const orgsLacking = (list: DeviceList, publicKey: string): string[] =>
  list.orgs.filter((org) => !org.devices.some((one) => one.publicKey === publicKey)).map((org) => org.org)

/** Requests to add some other device, which this one can confirm. */
export const requestsFromOthers = (list: DeviceList, ownPublicKey: string): DeviceRequest[] => list.requests.filter((one) => one.publicKey !== ownPublicKey)
