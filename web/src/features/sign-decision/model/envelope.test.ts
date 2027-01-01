import vectors from '../../../../../testdata/vectors.json' with { type: 'json' }
import { deviceKeyOf } from '@/entities/device-key'
import { fromBase64 } from '@/shared/public-key'
import { canonicalJson, type Json, timestampOf } from '@/shared/signed-text'
import { buildEnvelope, newEnvelopeId, signEnvelope } from './envelope'

const PKCS8_PREFIX = Uint8Array.from([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20])
const hexBytes = (hex: string): Uint8Array<ArrayBuffer> => Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16))

async function vectorDeviceKey() {
  const privateKey = await crypto.subtle.importKey('pkcs8', Uint8Array.from([...PKCS8_PREFIX, ...hexBytes(vectors.device.seed)]), 'Ed25519', false, ['sign'])
  const publicKey = await crypto.subtle.importKey('raw', fromBase64(vectors.device.publicKey), 'Ed25519', true, ['verify'])
  return deviceKeyOf({ privateKey, publicKey })
}

const AT = new Date('2026-11-24T12:00:00Z')

describe('a decision as an envelope', () => {
  const answer = { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20260101-000000-abcd' }, title: 'A request', choice: 'ア', text: '' } as const
  const envelope = buildEnvelope({ answer, account: 'alice', id: '00112233445566778899aabbccddeeff', at: AT })

  it('is the vector envelope, byte for byte, and keeps the notes only the log holds out of it', () => {
    expect(canonicalJson(envelope as unknown as Json)).toBe(vectors.envelope.canonical)
    expect(JSON.stringify(envelope)).not.toContain('A request')
  })

  it('is signed with the vector’s signature by the device key, under the device’s id', async () => {
    const signed = await signEnvelope(await vectorDeviceKey(), 'laptop', envelope)
    expect(signed).toEqual({ body: envelope, signer: 'laptop', signature: vectors.envelope.signature })
  })

  it('leaves the choice out when there is none, and writes the time to the second', () => {
    const open = buildEnvelope({ answer: { ...answer, choice: undefined as never, text: 'Go.' }, account: 'alice', id: 'a'.repeat(32), at: new Date('2026-11-24T12:00:00.789Z') })
    expect(open.payload).toEqual({ text: 'Go.' })
    expect(open.at).toBe('2026-11-24T12:00:00Z')
  })

  it('gets a new id of 32 lowercase hex characters each time', () => {
    const ids = new Set(Array.from({ length: 20 }, newEnvelopeId))
    expect(ids.size).toBe(20)
    for (const id of ids) expect(id).toMatch(/^[0-9a-f]{32}$/)
  })
})

it('writes times to the second', () => {
  expect(timestampOf(new Date('2026-11-24T12:00:00.999Z'))).toBe('2026-11-24T12:00:00Z')
})
