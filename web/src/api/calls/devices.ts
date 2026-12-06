import type { DeviceList } from '../../../../bindings/DeviceList'
import { at } from '../routes'
import type { Transport } from './transport'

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
}

export const devicesCalls = ({ get }: Transport): DevicesCalls => ({
  devices: () => get<DeviceList>(at('GET /api/devices')),
})
