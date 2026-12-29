// The devices part of the mock node: the Client API routes of docs/protocol.md that list devices, take a
// request to add one, take a signed change, and check the signature of a decision. It verifies signatures
// as the real node does, so the client's signing is exercised end to end.
import type { Device, DeviceChange, DeviceList, DeviceRequest, Envelope, Signed } from '../api/clientApi.ts'
import { fromBase64 } from '../device/bytes.ts'
import { claimOf, custodyOf, waitsForRoot } from '../device/custody.ts'
import type { Json } from '../device/canonical.ts'
import { deviceIdOf, pairingCodeOf, publicKeyBytes } from '../device/fingerprint.ts'
import { signedText, type SignedKind } from '../device/signing.ts'
import { timestampOf } from '../device/time.ts'

const DAY = 24 * 60 * 60_000
const MAX_AGE = 7 * DAY
/** A message is good for an hour, not a week (docs/protocol.md, "Messages to agents"). */
const MESSAGE_MAX_AGE = 60 * 60_000
const MAX_AHEAD = 5 * 60_000
const MAX_REQUESTS = 10
const MAX_LABEL = 80

/** A refusal: the status and message the node answers with. */
export interface Refusal {
  status: number
  message: string
}

const refuse = (status: number, message: string): Refusal => ({ status, message })

export const isRefusal = (value: unknown): value is Refusal => typeof value === 'object' && value !== null && 'status' in value && 'message' in value

export interface MockDevices {
  list: () => DeviceList
  /** The ids of the account's devices, in any org. */
  deviceIds: () => ReadonlySet<string>
  /** Keeps a request to add a device, as `POST /api/devices/requests` does. */
  request: (body: unknown) => Promise<DeviceRequest | Refusal>
  /** Applies a change signed by one of the account's devices, or says the root's node holds it: an add of a key that ranks above the one that signed it. */
  change: (body: unknown) => Promise<Refusal | 'held' | undefined>
  /** Checks that the envelope is the account's, fresh, and signed by a device its org holds. */
  checkEnvelope: (org: string, team: string, signed: unknown) => Promise<Refusal | undefined>
  /** Checks that the message is the account's, fresh (an hour), for this team, and signed under the message kind by a device its org holds. */
  checkMessage: (org: string, team: string, signed: unknown) => Promise<Refusal | undefined>
  /** What `agency device-add` does on the node's terminal: adds the first device, after the codes were compared. */
  addFromTerminal: (pairingCode: string) => boolean
  /** The device of `org` that signed this document under `kind`, when its signature verifies; nothing for a document that is not one, a device the org does not list, or a signature that does not verify. */
  signerOf: (org: string, kind: SignedKind, signed: unknown) => Promise<Device | undefined>
}

const isSigned = (value: unknown): value is Signed<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && 'body' in value && 'signer' in value && 'signature' in value && typeof value.signer === 'string' && typeof value.signature === 'string' && typeof value.body === 'object' && value.body !== null

async function verifies(device: Device, kind: SignedKind, signed: Signed<Record<string, unknown>>): Promise<boolean> {
  try {
    const key = await crypto.subtle.importKey('raw', publicKeyBytes(device.publicKey), 'Ed25519', false, ['verify'])
    return await crypto.subtle.verify('Ed25519', key, fromBase64(signed.signature), signedText(kind, signed.body as Json))
  } catch {
    return false
  }
}

const isFresh = (at: unknown, now: number, maxAge: number = MAX_AGE): boolean => typeof at === 'string' && Date.parse(at) >= now - maxAge && Date.parse(at) <= now + MAX_AHEAD

export function createMockDevices(orgs: readonly string[], account: string, initial: ReadonlyArray<Pick<Device, 'id' | 'label' | 'publicKey' | 'custody'> & { in?: readonly string[] }> = [], takesRename = false): MockDevices {
  const seededIn = (org: string): readonly Device[] => initial.filter((one) => one.in === undefined || one.in.includes(org)).map(({ in: _in, ...one }) => ({ ...one, addedAt: timestampOf(new Date()) }))
  let devices = new Map<string, readonly Device[]>(orgs.map((org) => [org, seededIn(org)]))
  let requests: readonly DeviceRequest[] = []

  // As the node lists them: a request waits until every org holds its key, not only until the first does.
  const isAddedEverywhere = (publicKey: string): boolean => [...devices.values()].every((held) => held.some((one) => one.publicKey === publicKey))
  const list = (): DeviceList => ({ orgs: [...devices].map(([org, held]) => ({ org, devices: [...held] })), requests: requests.filter((one) => !isAddedEverywhere(one.publicKey)) })
  const holder = (org: string, id: string): Device | undefined => devices.get(org)?.find((one) => one.id === id)
  const add = (org: string, device: Device): void => void (devices = new Map([...devices, [org, [...(devices.get(org) ?? []), device]]]))

  const request: MockDevices['request'] = async (body) => {
    if (typeof body !== 'object' || body === null || !('label' in body) || !('publicKey' in body) || typeof body.label !== 'string' || typeof body.publicKey !== 'string') return refuse(400, 'The request is malformed.')
    const label = body.label.trim()
    // As the node: a custody is one of the three words, and a request that says none is a `file` key.
    const custody = 'custody' in body ? body.custody : undefined
    if (custody !== undefined && claimOf({ custody: custody as never }).status !== 'claims') return refuse(400, 'Unknown custody.')
    if (label.length < 1 || label.length > MAX_LABEL) return refuse(400, 'The label is 1 to 80 characters.')
    let code: string
    try {
      code = await pairingCodeOf(body.publicKey)
    } catch {
      return refuse(400, 'That is not a public key.')
    }
    const existing = requests.find((one) => one.publicKey === body.publicKey)
    if (existing !== undefined) return existing
    if (requests.length >= MAX_REQUESTS) return refuse(429, 'Too many requests are waiting.')
    const asked: DeviceRequest = { label, publicKey: body.publicKey, deviceId: deviceIdOf(code), pairingCode: code, requestedAt: timestampOf(new Date()), ...(custody === undefined ? {} : { custody: custody as DeviceRequest['custody'] }) }
    requests = [...requests, asked]
    return asked
  }

  const change: MockDevices['change'] = async (body) => {
    if (!isSigned(body)) return refuse(400, 'The change is malformed.')
    const { org, account: changed, op, at } = body.body as { org?: string; account?: string; op?: string; at?: string; device?: unknown }
    if (org === undefined || !devices.has(org)) return refuse(404, 'No such organization.')
    if (changed !== account) return refuse(403, 'That is not this node’s account.')
    const signer = holder(org, body.signer)
    if (signer === undefined) return refuse(403, 'Only one of the account’s devices can sign a change; the first device is added from the node’s terminal.')
    if (!(await verifies(signer, 'device', body))) return refuse(401, 'The signature does not match.')
    if (!isFresh(at, Date.now())) return refuse(400, 'The change is too old or from the future.')
    if (op === 'add') {
      const device = (body.body as { device: Device }).device
      if ((devices.get(org) ?? []).some((one) => one.id === device.id || one.publicKey === device.publicKey)) return refuse(409, 'That device is already added.')
      // The root's node holds an add of a key that ranks above the key that signed it, for its owner to sign: nothing is added.
      if (device.custody !== undefined && claimOf(device).status === 'claims' && waitsForRoot(custodyOf(signer), device.custody)) return 'held'
      add(org, device)
      return undefined
    }
    if (op === 'remove') {
      const id = (body.body as { device: string }).device
      if (holder(org, id) === undefined) return refuse(409, 'There is no such device.')
      devices = new Map([...devices, [org, (devices.get(org) ?? []).filter((one) => one.id !== id)]])
      return undefined
    }
    // A node without the capability `deviceRename` does not know the op, and answers as it does for any change it cannot read.
    if (op === 'rename' && takesRename) {
      const { device: id, label } = body.body as { device?: string; label?: unknown }
      const target = typeof id === 'string' ? holder(org, id) : undefined
      if (target === undefined) return refuse(409, 'There is no such device.')
      if (typeof label !== 'string' || [...label].length < 1 || [...label].length > MAX_LABEL || /\p{Cc}/u.test(label)) return refuse(400, 'The label is 1 to 80 characters.')
      if (label === target.label) return refuse(409, 'The device already has this label.')
      // The root's node holds a rename of a key that ranks above the one that signed it, for its owner to sign: nothing is renamed.
      if (waitsForRoot(custodyOf(signer), custodyOf(target))) return 'held'
      devices = new Map([...devices, [org, (devices.get(org) ?? []).map((one) => (one.id === id ? { ...one, label } : one))]])
      return undefined
    }
    return refuse(400, 'The change is malformed.')
  }

  const checkEnvelope: MockDevices['checkEnvelope'] = async (org, team, signed) => {
    if (!isSigned(signed)) return refuse(400, 'The envelope is malformed.')
    const envelope = signed.body as Partial<Envelope>
    if (envelope.account !== account) return refuse(403, 'That is not this node’s account.')
    if (envelope.org !== org || envelope.team !== team) return refuse(400, 'The envelope is for another team.')
    const signer = holder(org, signed.signer)
    if (signer === undefined || !(await verifies(signer, 'envelope', signed))) return refuse(401, 'The device signature does not match.')
    return isFresh(envelope.at, Date.now()) ? undefined : refuse(400, 'The envelope is too old or from the future.')
  }

  const checkMessage: MockDevices['checkMessage'] = async (org, team, signed) => {
    if (!isSigned(signed)) return refuse(400, 'The message is malformed.')
    const message = signed.body as { account?: unknown; org?: unknown; team?: unknown; at?: unknown }
    if (message.account !== account) return refuse(403, 'That is not this node’s account.')
    if (message.org !== org || message.team !== team) return refuse(400, 'The message is for another team.')
    const signer = holder(org, signed.signer)
    if (signer === undefined || !(await verifies(signer, 'message', signed))) return refuse(401, 'The device signature does not match.')
    return isFresh(message.at, Date.now(), MESSAGE_MAX_AGE) ? undefined : refuse(400, 'The message is too old or from the future.')
  }

  const addFromTerminal: MockDevices['addFromTerminal'] = (pairingCode) => {
    const asked = requests.find((one) => one.pairingCode === pairingCode)
    if (asked === undefined) return false
    const device: Device = { id: asked.deviceId, label: asked.label, publicKey: asked.publicKey, addedAt: timestampOf(new Date()), ...(asked.custody === undefined ? {} : { custody: asked.custody }) }
    for (const org of orgs) if (!(devices.get(org) ?? []).some((one) => one.publicKey === device.publicKey)) add(org, device)
    requests = requests.filter((one) => one !== asked)
    return true
  }

  const deviceIds: MockDevices['deviceIds'] = () => new Set([...devices.values()].flatMap((held) => held.map((one) => one.id)))

  const signerOf: MockDevices['signerOf'] = async (org, kind, signed) => {
    if (!isSigned(signed)) return undefined
    const signer = holder(org, signed.signer)
    return signer !== undefined && (await verifies(signer, kind, signed)) ? signer : undefined
  }

  return { list, deviceIds, request, change, checkEnvelope, checkMessage, addFromTerminal, signerOf }
}

export type { DeviceChange }
