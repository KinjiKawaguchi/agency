import type { DeviceList } from '../api/clientApi'
import { DEVICES_LIVE_MS, POLL_MS } from '../api/queries'
import { enrollmentOf } from '../device/enrollment'
import type { DeviceKeyState } from '../device/useDeviceKey'

/**
 * How often the notice to add this device reads the list: often while the device is not added (so the notice changes when it asks and goes when it is approved), and at the
 * usual pace when it is, when there is no key to add, and before the list is read.
 */
export const noticePollMs = (key: DeviceKeyState, list: DeviceList | undefined): number =>
  list !== undefined && key.status === 'ready' && enrollmentOf(key.key.publicKey, list).status !== 'enrolled' ? DEVICES_LIVE_MS : POLL_MS
