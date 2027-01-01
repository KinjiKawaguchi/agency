// The devices of the account (`GET /api/devices`): what each org knows of them, the requests that wait for approval, and what the owner runs at the node to approve one. It is read
// once, here, before the screen of the browsers and apps sees it.
import type { Custody } from '../../../bindings/Custody'
import type { DeviceClient } from '../../../bindings/DeviceClient'
import type { DeviceList } from './clientApi'
import { anything, dict, list, maybe, obj, reading, text, word } from './shape'

const device = obj({ id: text, label: text, publicKey: text, addedAt: text, custody: maybe(word<Custody>()) })

const request = obj<DeviceList['requests'][number]>({
  label: text,
  publicKey: text,
  deviceId: text,
  pairingCode: text,
  requestedAt: text,
  custody: maybe(word<Custody>()),
  // How a request reached the node is shown as the node wrote it, whatever it is (`device/custodyScreen.test.tsx`).
  via: maybe(anything()),
})

export const readDeviceList = reading(
  obj<DeviceList>({ orgs: list(obj({ org: text, devices: list(device) })), requests: list(request), clients: maybe(dict(word<DeviceClient>())), node: maybe(obj({ url: text, dataDir: text, command: text })) }),
  'device list',
)
