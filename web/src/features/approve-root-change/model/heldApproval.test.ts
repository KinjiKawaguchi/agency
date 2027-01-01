import vectors from '../../../../../testdata/vectors.json' with { type: 'json' }
import { fromBase64 } from '@/shared/public-key'
import { deviceKeyOf } from '@/entities/device-key'
import { canonicalJson, type Json, signedText } from '@/shared/signed-text'
import { heldApprovalOf, heldChangeDigest, heldChangeText, newOnce, signHeldApproval } from './heldApproval'
import { VECTOR_TERMS } from '@/test/heldTerms'
import { readHeldTerms } from '@/api/heldTerms'

// PKCS#8 for an Ed25519 key is this prefix followed by the 32-byte seed (RFC 8410).
const PKCS8_PREFIX = Uint8Array.from([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20])
const hexBytes = (hex: string): Uint8Array<ArrayBuffer> => Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16))

const vector = vectors.heldApproval
const MADE = new Date('2026-12-17T12:00:00Z')
const ONCE = '00112233445566778899aabbccddeeff'

/** The vector's browser key (the device seed's), as a browser would hold it. */
async function browserKey() {
  const privateKey = await crypto.subtle.importKey('pkcs8', Uint8Array.from([...PKCS8_PREFIX, ...hexBytes(vectors.device.seed)]), 'Ed25519', false, ['sign'])
  const publicKey = await crypto.subtle.importKey('raw', fromBase64(vectors.device.publicKey), 'Ed25519', true, ['verify'])
  return deviceKeyOf({ privateKey, publicKey })
}

describe('an approval of a held change, as the browser makes it', () => {
  it('digests the change it read as the protocol does, without its words and when it came', async () => {
    const terms = readHeldTerms(VECTOR_TERMS)
    expect(heldChangeText(terms.change)).toBe(vector.change.canonical)
    expect(await heldChangeDigest(terms.change)).toBe(vector.change.digest)
  })

  it('digests a change the same with the fields of its lines and without them, as the protocol does', () => {
    const { change } = readHeldTerms(VECTOR_TERMS)
    expect(heldChangeText({ ...change, changeDetails: [{ kind: 'added', about: 'member', id: 'bob' }] })).toBe(vector.change.canonical)
  })

  it('makes the vector’s approval body, its signed text and its signature with the browser’s key', async () => {
    const key = await browserKey()
    expect(key.publicKey).toBe(vector.browser.publicKey)
    const body = await heldApprovalOf(readHeldTerms(VECTOR_TERMS), vector.browser.signer, MADE, ONCE)
    expect(canonicalJson(body as unknown as Json)).toBe(vector.browser.canonical)
    expect(new TextDecoder().decode(signedText('held-approval', body as unknown as Json))).toBe(vector.browser.signingText)
    const signed = await signHeldApproval(key, body)
    expect(signed).toEqual({ body, signer: vector.browser.signer, signature: vector.browser.signature })
  })

  it('signs under its own kind line: the same body under another kind is another text', async () => {
    const body = await heldApprovalOf(readHeldTerms(VECTOR_TERMS), vector.browser.signer, MADE, ONCE)
    for (const kind of ['device', 'envelope', 'message', 'org'] as const) expect(signedText(kind, body as unknown as Json)).not.toEqual(signedText('held-approval', body as unknown as Json))
  })

  it('ends 10 minutes after it is made, and names a change by a digest that moves with every field', async () => {
    const terms = readHeldTerms(VECTOR_TERMS)
    const body = await heldApprovalOf(terms, vector.browser.signer, MADE, ONCE)
    expect(body.ends).toBe('2026-12-17T12:10:00Z')
    const other = readHeldTerms({ ...VECTOR_TERMS, change: { ...vector.held, kpi: 'retention' } })
    expect((await heldApprovalOf(other, vector.browser.signer, MADE, ONCE)).change).not.toBe(body.change)
  })

  it('takes a new once each time, 32 lowercase hex characters', () => {
    const [one, two] = [newOnce(), newOnce()]
    expect(one).toMatch(/^[0-9a-f]{32}$/)
    expect(one).not.toBe(two)
  })
})
