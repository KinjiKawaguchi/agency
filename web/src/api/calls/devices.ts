import type { DeviceChange, DeviceChangeResult, DeviceList, DeviceRequest, DeviceRequestInput, Signed } from '../clientApi'
import { at } from '../routes'
import type { Transport } from './transport'

export interface DevicesCalls {
  /** The account's devices in each org, and the devices waiting to be added. */
  devices: () => Promise<DeviceList>
  /** Asks the node to add this device; a device that is already added confirms it after comparing the pairing codes. */
  requestDevice: (input: DeviceRequestInput) => Promise<DeviceRequest>
  /** Adds a device: a change signed by one of the account's devices. */
  submitDeviceChange: (change: Signed<DeviceChange>) => Promise<DeviceChangeResult>
}

export const devicesCalls = ({ get, post }: Transport): DevicesCalls => ({
  devices: () => get<DeviceList>(at('GET /api/devices')),
  requestDevice: (input) => post<DeviceRequest>(at('POST /api/devices/requests'), input),
  submitDeviceChange: (change) => post<DeviceChangeResult>(at('POST /api/devices/changes'), change),
})
