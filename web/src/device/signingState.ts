import { useApi } from '../api/context'
import type { Custody } from '../api/clientApi'
import { devicesQuery } from '../api/queries'
import { useRead } from '../reading/useRead'
import { custodyIn, deviceIdIn } from './enrollment'
import { useDeviceKey } from './useDeviceKey'

/** This device cannot sign: its browser cannot make keys, or it is not added to the team's org. */
export class CannotSignError extends Error {
  readonly reason: 'unsupported' | 'not-added'

  constructor(reason: 'unsupported' | 'not-added') {
    super(reason === 'unsupported' ? 'This browser cannot make the key that signs decisions.' : 'This device is not added to this organization.')
    this.name = 'CannotSignError'
    this.reason = reason
  }
}

/** The browser could not make the signature with the key it holds. No node was asked, so nothing is known of a connection. */
export class SignatureFailedError extends Error {
  constructor(cause: unknown) {
    super('This browser could not sign with its key.', { cause })
    this.name = 'SignatureFailedError'
  }
}

/**
 * Whether this device can sign for `org`, as far as is known: `checking` while the key or the node's list is still coming, and `unknown` once the list could not be read,
 * which says nothing of whether the key is added.
 */
export type SigningState = 'checking' | 'unknown' | 'ready' | 'not-added' | 'unsupported'

export function useSigningState(org: string): SigningState {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status === 'unsupported' || key.status === 'failed') return 'unsupported'
  if (key.status !== 'ready' || devices.status === 'loading') return 'checking'
  if (devices.status !== 'complete') return 'unknown'
  return deviceIdIn(devices.value, key.key.publicKey, org) === undefined ? 'not-added' : 'ready'
}

/** Whether this browser has asked to be added and its request still waits for a device to approve it: what "not added" means for someone who has done what the screen would ask. */
export function useHasAskedToBeAdded(): boolean {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status !== 'ready' || devices.status !== 'complete') return false
  return devices.value.requests.some((request) => request.publicKey === key.key.publicKey)
}

/** Where this device's key is kept in `org`, as the org lists it; nothing while that is being read or could not be, and for a key the org does not hold. */
export function useDeviceCustody(org: string): Custody | undefined {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status !== 'ready' || devices.status !== 'complete') return undefined
  return custodyIn(devices.value, key.key.publicKey, org)
}
