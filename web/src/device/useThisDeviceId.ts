import { useApi } from '../api/context'
import { devicesQuery } from '../api/queries'
import { useRead } from '../reading/useRead'
import { enrollmentOf } from './enrollment'
import { useDeviceKey } from './useDeviceKey'

/**
 * The id this browser's device has in the account's orgs (`Device.id`), once the node lists the key; nothing before that, and nothing
 * for a browser that has no key or is not added, and nothing while the node's list is being read or could not be: a registration that names its device (a push
 * subscription) is made when there is an id and not before, so those four need no telling apart.
 */
export function useThisDeviceId(): string | undefined {
  const key = useDeviceKey()
  const devices = useRead({ ...devicesQuery(useApi()), enabled: key.status === 'ready' })
  if (key.status !== 'ready' || devices.status !== 'complete') return undefined
  const enrollment = enrollmentOf(key.key.publicKey, devices.value)
  return enrollment.status === 'enrolled' ? enrollment.deviceId : undefined
}
