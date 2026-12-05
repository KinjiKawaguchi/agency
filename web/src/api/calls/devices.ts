import type { DeviceChange } from '../../../../bindings/DeviceChange'
import type { DeviceChangeResult } from '../../../../bindings/DeviceChangeResult'
import type { DeviceList } from '../../../../bindings/DeviceList'
import type { DeviceRequest } from '../../../../bindings/DeviceRequest'
import type { DeviceRequestInput } from '../../../../bindings/DeviceRequestInput'
import type { Signed } from '../../../../bindings/Signed'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { Custody } from '../../../../bindings/Custody'
export type { Device } from '../../../../bindings/Device'
export type { DeviceChange } from '../../../../bindings/DeviceChange'
export type { DeviceChangeResult } from '../../../../bindings/DeviceChangeResult'
export type { DeviceList } from '../../../../bindings/DeviceList'
export type { DeviceRequest } from '../../../../bindings/DeviceRequest'
export type { DeviceRequestInput } from '../../../../bindings/DeviceRequestInput'
export type { DeviceChangeOutcome } from '../../../../bindings/DeviceChangeOutcome'

export interface DevicesCalls {
  /** The account's devices in each org, and the devices waiting to be added. */
  devices: () => Promise<DeviceList>
  /** Asks the node to add this device; a device that is already added confirms it after comparing the pairing codes. */
  requestDevice: (input: DeviceRequestInput) => Promise<DeviceRequest>
  /** Adds a device: a change signed by one of the account's devices. */
  submitDeviceChange: (change: Signed<DeviceChange>) => Promise<DeviceChangeResult>
}

export const devicesCalls = ({ get, post }: Transport): DevicesCalls => ({
  devices: async () => checked((await import('../devicesAnswers')).readDeviceList)(await get<unknown>(at('GET /api/devices'))),
  requestDevice: (input) => post<DeviceRequest>(at('POST /api/devices/requests'), input),
  submitDeviceChange: (change) => post<DeviceChangeResult>(at('POST /api/devices/changes'), change),
})
