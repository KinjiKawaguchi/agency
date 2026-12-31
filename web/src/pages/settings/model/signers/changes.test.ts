import vectors from '../../../../../../testdata/vectors.json' with { type: 'json' }
import type { Custody, Device, DeviceRequest } from '@/api/clientApi'
import { claimOf, custodyToSign, isCustody } from '@/device/custody'
import { deviceKeyOf } from '@/device/deviceKey'
import { deviceIdOf, fromBase64 } from '@/shared/public-key'
import { canonicalJson, type Json, signedText } from '@/shared/signed-text'
import { addChangeFor, signChange } from './changes'
import { removeChangeFor } from './removal'

const PKCS8_PREFIX = Uint8Array.from([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20])
const hexBytes = (hex: string): Uint8Array<ArrayBuffer> => Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16))

async function vectorDeviceKey() {
  const privateKey = await crypto.subtle.importKey('pkcs8', Uint8Array.from([...PKCS8_PREFIX, ...hexBytes(vectors.device.seed)]), 'Ed25519', false, ['sign'])
  const publicKey = await crypto.subtle.importKey('raw', fromBase64(vectors.device.publicKey), 'Ed25519', true, ['verify'])
  return deviceKeyOf({ privateKey, publicKey })
}

const AT = new Date('2026-11-24T12:00:00Z')

describe('adding a device', () => {
  const request: DeviceRequest = { label: 'Laptop', publicKey: vectors.device.publicKey, deviceId: 'laptop', pairingCode: vectors.device.pairingCode, requestedAt: '2026-11-24T11:59:00Z' }

  it('is the vector device change, byte for byte', () => {
    expect(canonicalJson(addChangeFor(request, 'acme', 'alice', AT) as unknown as Json)).toBe(vectors.deviceChange.canonical)
  })

  it.each([
    ['hardware', vectors.deviceChangeHardware],
    ['browser', vectors.deviceChangeBrowser],
    ['file', vectors.deviceChangeFile],
  ] as const)('is the vector device change with its custody (%s), byte for byte and signed as the vector is', async (custody, vector) => {
    const tablet: DeviceRequest = { label: 'Tablet', publicKey: 'VV9GnCIYjpABW92FuIlnjUWfhr349700lxsQubOFhgk=', deviceId: 'd-71857d1d2d3d', pairingCode: '7185-7d1d-2d3d', requestedAt: '2026-11-24T11:59:00Z', custody }
    const change = addChangeFor(tablet, 'acme', 'alice', AT)
    expect(canonicalJson(change as unknown as Json)).toBe(vector.canonical)
    expect(await signChange(await vectorDeviceKey(), 'laptop', change)).toEqual({ body: change, signer: 'laptop', signature: vector.signature })
  })

  it('names a device by its pairing code', () => {
    expect(deviceIdOf(vectors.device.pairingCode)).toBe('d-dbc298251c51')
  })

  it('is signed as kind device, so it does not pass as a decision', async () => {
    const key = await vectorDeviceKey()
    const body = addChangeFor(request, 'acme', 'alice', AT) as unknown as Json
    const publicKey = await crypto.subtle.importKey('raw', fromBase64(vectors.device.publicKey), 'Ed25519', true, ['verify'])
    const signature = fromBase64(await key.sign(signedText('device', body)))
    expect(await crypto.subtle.verify('Ed25519', publicKey, signature, signedText('device', body))).toBe(true)
    expect(await crypto.subtle.verify('Ed25519', publicKey, signature, signedText('envelope', body))).toBe(false)
  })
})

describe('the custody an approving device signs into the add', () => {
  const RANKED: readonly Custody[] = ['file', 'browser', 'hardware']
  const request = (custody?: string): DeviceRequest => ({ label: 'Tablet', publicKey: 'new-key', deviceId: 'd-1', pairingCode: 'aaaa-bbbb-cccc', requestedAt: '2026-11-24T11:59:00Z', ...(custody === undefined ? {} : { custody: custody as Custody }) })
  /** The device an add names. */
  const added = (custody?: string): Device => addChangeFor(request(custody), 'acme', 'alice', AT).device as Device

  it('is never higher than the request claimed: not for any claim, and not for a word it has none for', () => {
    const rank = (custody: Custody | undefined): number => (custody === undefined ? 0 : RANKED.indexOf(custody))
    for (const claimed of [undefined, 'file', 'browser', 'hardware', 'enclave', 'toString'] as const) {
      const claimedRank = claimed !== undefined && isCustody(claimed) ? rank(claimed) : 0
      expect(rank(custodyToSign(claimOf(request(claimed)))), `claimed ${claimed}`).toBeLessThanOrEqual(claimedRank)
    }
  })

  it('is what the request claimed, so that a browser’s claim is signed as a browser and never as hardware', () => {
    expect(added('browser').custody).toBe('browser')
    expect(added('hardware').custody).toBe('hardware')
    expect(added('file').custody).toBe('file')
  })

  it('says nothing when the request said nothing, or said what this page has no word for', () => {
    expect('custody' in added()).toBe(false)
    expect('custody' in added('enclave')).toBe(false)
  })
})

describe('removing a device', () => {
  it('signs a removal under the device kind line, as the Android library does: the web text of the change is the vector text byte for byte', async () => {
    const removal = removeChangeFor('acme', 'alice', 'd-71857d1d2d3d', new Date('2026-11-24T12:00:00Z'))
    for (const vector of [vectors.deviceChangeRemove.ed25519, vectors.deviceChangeRemove.p256]) {
      expect(canonicalJson(removal)).toBe(vector.canonical)
      expect(new TextDecoder().decode(signedText('device', removal))).toBe(vector.signedText)
    }
    const key = await vectorDeviceKey()
    const signed = await signChange(key, vectors.deviceChangeRemove.ed25519.signer, removal)
    expect(signed.signature).toBe(vectors.deviceChangeRemove.ed25519.signature)
    const point = fromBase64(vectors.deviceChangeRemove.p256.publicKey.replace(/^p256:/, ''))
    const p256 = await crypto.subtle.importKey('raw', point, { name: 'ECDSA', namedCurve: 'P-256' }, false, ['verify'])
    const ecdsa = { name: 'ECDSA', hash: 'SHA-256' }
    expect(await crypto.subtle.verify(ecdsa, p256, fromBase64(vectors.deviceChangeRemove.p256.signature), signedText('device', removal))).toBe(true)
  })
})
