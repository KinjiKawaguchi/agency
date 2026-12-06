import type { DeviceChange } from '../../../../bindings/DeviceChange'
import type { DeviceChangeResult } from '../../../../bindings/DeviceChangeResult'
import type { DeviceRequest } from '../../../../bindings/DeviceRequest'
import type { DeviceRequestInput } from '../../../../bindings/DeviceRequestInput'
import type { Signed } from '../../../../bindings/Signed'
import { at } from '../routes'
import type { Transport } from './transport'

export interface DeviceChangeCalls {
  /** Asks the node to add this device; a device that is already added confirms it after comparing the pairing codes. */
  requestDevice: (input: DeviceRequestInput) => Promise<DeviceRequest>
  /** Adds a device: a change signed by one of the account's devices. */
  submitDeviceChange: (change: Signed<DeviceChange>) => Promise<DeviceChangeResult>
}

// The calls only the devices page makes (the sheet that removes one, the approval of a request): they are fetched with the page (`api.calls(deviceChangeCalls)`), not with the script every page loads.
export const deviceChangeCalls = ({ post }: Transport): DeviceChangeCalls => ({
  requestDevice: (input) => post<DeviceRequest>(at('POST /api/devices/requests'), input),
  submitDeviceChange: (change) => post<DeviceChangeResult>(at('POST /api/devices/changes'), change),
})
