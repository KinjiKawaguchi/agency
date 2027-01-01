import samples from '../../../../../testdata/conversation-text.json' with { type: 'json' }
import surrogates from '../../../../../testdata/message-text-surrogates.json' with { type: 'json' }
import vectors from '../../../../../testdata/vectors.json' with { type: 'json' }
import { fromBase64 } from '@/shared/public-key'
import { canonicalJson, type Json, signDocument, signedText } from '@/shared/signed-text'
import { buildMessage } from './message'
import { MAX_MESSAGE_CHARACTERS, messageTextProblem } from '@/shared/messageText'

// PKCS#8 for an Ed25519 key is this prefix followed by the 32-byte seed (RFC 8410).
const PKCS8_PREFIX = Uint8Array.from([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20])
const hexBytes = (hex: string): Uint8Array<ArrayBuffer> => Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16))
const parse = (canonical: string): Json => JSON.parse(canonical) as Json

async function vectorSigner() {
  const privateKey = await crypto.subtle.importKey('pkcs8', Uint8Array.from([...PKCS8_PREFIX, ...hexBytes(vectors.device.seed)]), 'Ed25519', false, ['sign'])
  const publicKey = await crypto.subtle.importKey('raw', fromBase64(vectors.device.publicKey), 'Ed25519', true, ['verify'])
  return { privateKey, publicKey, sign: async (bytes: Uint8Array<ArrayBuffer>) => btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.sign('Ed25519', privateKey, bytes)))) }
}

describe('a message as the protocol signs it', () => {
  it('writes the canonical text of the message vectors byte for byte, with and without a reply', () => {
    for (const vector of [vectors.message, vectors.messageWithReply]) expect(canonicalJson(parse(vector.canonical))).toBe(vector.canonical)
  })

  it('builds the body of the vector: its fields only, none for an absent reply', () => {
    const body = parse(vectors.message.canonical) as Record<string, string>
    const built = buildMessage({ org: 'acme', team: 'app', to: 'lead', text: body.text ?? '', account: 'alice', id: body.id ?? '', at: new Date(body.at ?? '') })
    expect(canonicalJson(built as unknown as Json)).toBe(vectors.message.canonical)
    expect(Object.keys(built)).not.toContain('inReplyTo')
    const withReply = parse(vectors.messageWithReply.canonical) as Record<string, string>
    expect(canonicalJson(buildMessage({ org: 'acme', team: 'app', to: 'lead', text: withReply.text ?? '', inReplyTo: 'r-7f3a', account: 'alice', id: withReply.id ?? '', at: new Date(withReply.at ?? '') }) as unknown as Json)).toBe(vectors.messageWithReply.canonical)
  })

  it('signs under the message kind line and reproduces the vectors’ signatures, and the signature is no signature of another kind', async () => {
    const signer = await vectorSigner()
    for (const vector of [vectors.message, vectors.messageWithReply]) {
      const signed = await signDocument(signer, 'message', parse(vector.canonical), vector.signer)
      expect(signed.signature).toBe(vector.signature)
      expect(await crypto.subtle.verify('Ed25519', signer.publicKey, fromBase64(vector.signature), signedText('envelope', parse(vector.canonical)))).toBe(false)
    }
  })
})

const fromUnits = (units: readonly number[]): string => String.fromCharCode(...units)

describe('the text of a message with UTF-16 surrogates', () => {
  it.each(surrogates.refused.map((one) => [one.why, fromUnits(one.codeUnits)] as const))('refuses as hidden: %s', (_why, text) => {
    expect(messageTextProblem(text)).toBe('hidden')
  })

  it.each(surrogates.taken.map((one) => [one.why, fromUnits(one.codeUnits)] as const))('takes: %s', (_why, text) => {
    expect(messageTextProblem(text)).toBeNull()
  })

  it('refuses the two the issue names, written as escapes', () => {
    expect(messageTextProblem('\uD800')).toBe('hidden')
    expect(messageTextProblem('\uDC00')).toBe('hidden')
  })

  it('refuses one that stands after white space, which is trimmed, and one at the limit, which is counted as the node counts', () => {
    expect(messageTextProblem(`  \uD800\n`)).toBe('hidden')
    expect(messageTextProblem(`${'a'.repeat(MAX_MESSAGE_CHARACTERS)}\uD800`)).toBe('tooLong')
  })
})

describe('the text of a message', () => {
  it.each(samples.taken.map((text) => [text.slice(0, 30), text] as const))('takes the sample %j', (_name, text) => {
    expect(messageTextProblem(text)).toBeNull()
  })

  it.each(samples.refused.map((one) => [one.why, one.text] as const))('refuses the sample: %s', (_why, text) => {
    expect(messageTextProblem(text)).not.toBeNull()
  })

  it('takes exactly the most characters and refuses one more, counting a character as the node does', () => {
    expect(messageTextProblem('a'.repeat(MAX_MESSAGE_CHARACTERS))).toBeNull()
    expect(messageTextProblem('a'.repeat(MAX_MESSAGE_CHARACTERS + 1))).toBe('tooLong')
    expect(messageTextProblem('\u{1F44D}'.repeat(MAX_MESSAGE_CHARACTERS))).toBeNull()
  })

  it('trims before it counts, so white space around a message is not a problem', () => {
    expect(messageTextProblem(`  hello \n`)).toBeNull()
    expect(messageTextProblem(`${' '.repeat(10)}${'a'.repeat(MAX_MESSAGE_CHARACTERS)}`)).toBeNull()
  })
})
