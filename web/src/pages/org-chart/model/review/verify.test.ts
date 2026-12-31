import type { DraftApprovalTerms } from '../../../../../../bindings/DraftApprovalTerms'
import type { DraftAsked } from '../../../../../../bindings/DraftAsked'
import type { RootApproval } from '../../../../../../bindings/RootApproval'
import vectors from '../../../../../../testdata/vectors.json' with { type: 'json' }
import { fromBase64 } from '@/shared/public-key'
import { signedText } from '@/shared/signed-text'
import { approvalOf, checkTerms, digestOf, draftCode, resultOf, sameBase } from './verify'
import { canonical } from './words'
import { base, draft, lines } from './example.testdata'

const vector = vectors.rootApproval
const approval: RootApproval = JSON.parse(vector.browser.canonical)
const terms: DraftApprovalTerms = {
  org: 'studio', root: 'test', account: 'owner', after: 4, afterDigest: base.digest,
  draft: await digestOf(draft.definition), words: lines, custody: 'browser',
}

it('reproduces both digests and the browser approval bytes signed in the interoperability vector', async () => {
  expect(await digestOf(JSON.parse(vector.draft.canonical))).toBe(vector.draft.digest)
  expect(await digestOf(vector.words.lines)).toBe(vector.words.digest)
  const body = await approvalOf({ ...approval, words: vector.words.lines, custody: 'browser' }, vector.browser.signer, new Date(approval.at), approval.once)
  expect(canonical(body)).toBe(vector.browser.canonical)
  const bytes = signedText('root-approval', body)
  expect(new TextDecoder().decode(bytes)).toBe(vector.browser.signingText)
  const key = await crypto.subtle.importKey('raw', fromBase64(vector.browser.publicKey), 'Ed25519', false, ['verify'])
  expect(await crypto.subtle.verify('Ed25519', key, fromBase64(vector.browser.signature), bytes)).toBe(true)
})

it('requires the complete newest version, chain, digest, matching words and browser custody', async () => {
  expect(sameBase(base, { ...base, digest: 'b'.repeat(64) })).toBe(false)
  expect(sameBase(base, { ...base, definition: { ...base.definition, org: 'other' } })).toBe(false)
  expect(await checkTerms(base, draft, terms, false)).toBe('ready')
  expect(await checkTerms(base, draft, { ...terms, custody: 'hardware' }, true)).toBe('hardware')
  for (const patch of [
    { org: 'other' }, { root: 'other' }, { account: 'other' }, { after: 5 }, { afterDigest: 'b'.repeat(64) },
    { draft: base.digest }, { words: lines.slice(1) }, { custody: 'file' as const }, { presence: { machine: 'Other' } },
  ]) expect(await checkTerms(base, draft, { ...terms, ...patch }, true)).toBe('mismatch')
})

it('offers a prompt only at a ready machine identified by both answers', async () => {
  const presence = { machine: 'Studio', prompt: 'ready' as const }
  const here = { ...base, presence }
  const offer = { ...terms, presence }
  expect(await checkTerms(here, draft, offer, true)).toBe('ready')
  expect(await checkTerms(here, draft, offer, false)).toBe('mismatch')
  expect(await checkTerms(here, draft, terms, true)).toBe('mismatch')
  expect(await checkTerms(here, draft, { ...terms, presence: { ...presence, machine: 'Other' } }, true)).toBe('mismatch')
  expect(await checkTerms(here, draft, { ...terms, presence: { ...presence, prompt: 'up' } }, true)).toBe('busy')
})

it('binds a prompt to the entire approval and accepts only the intended version', () => {
  const machine = 'Studio'
  const result: DraftAsked = { org: approval.org, machine, once: approval.once, code: draftCode(approval.draft), state: 'waiting' }
  const signed = { org: approval.org, version: approval.after + 1 }
  expect(resultOf(approval, machine, result)).toBe('waiting')
  expect(resultOf(approval, machine, { ...result, state: 'signed', ...signed })).toBe('signed')
  expect(resultOf(approval, undefined, signed)).toBe('signed')
  expect(resultOf(approval, machine, signed)).toBe('mismatch')
  expect(resultOf(approval, undefined, result)).toBe('mismatch')
  for (const patch of [{ org: 'else' }, { machine: 'else' }, { once: 'else' }, { code: 'else' }, { version: approval.after }]) {
    expect(resultOf(approval, machine, { ...result, ...patch })).toBe('mismatch')
  }
})
