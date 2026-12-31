import type { DraftApproval } from '../../../../../../bindings/DraftApproval'
import type { DraftApprovalTerms } from '../../../../../../bindings/DraftApprovalTerms'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { OrgDefinition } from '@/api/clientApi'
import { ApiError } from '@/api/errors'
import { draftOrg } from '../draft'
import { signedText } from '@/shared/signed-text'
import { base, draft, lines } from './example.testdata'
import { review, confirmReview, type Channel, type ReviewInput } from './flow'
import { poll } from './progress'
import { digestOf, draftCode } from './verify'

function harness(source: DraftBase = base) {
  const sign = vi.fn(async (_bytes: Uint8Array) => 'signature')
  const input: ReviewInput = { base: source, changes: draft.rows.map((row) => row.change), canWait: source.presence !== undefined }
  const device = vi.fn<Channel['device']>().mockResolvedValue({ id: 'browser', key: { publicKey: 'test', pairingCode: 'test', sign } })
  const draftBase = vi.fn<Channel['calls']['draftBase']>().mockResolvedValue(source)
  const draftTerms = vi.fn<Channel['calls']['draftTerms']>(async (org: string, body: OrgDefinition): Promise<DraftApprovalTerms> => ({
    org, root: 'test', account: 'owner', after: 4, afterDigest: source.digest, draft: await digestOf(body), words: lines,
    custody: 'browser', ...(source.presence && { presence: source.presence }),
  }))
  const approveDraft = vi.fn<Channel['calls']['approveDraft']>(async (org: string, { draft, approval }: DraftApproval) =>
    source.presence ? { org, state: 'waiting', once: approval.body.once, code: draftCode(approval.body.draft), machine: source.presence.machine }
      : { org, version: draft.version })
  const draftAsked = vi.fn<Channel['calls']['draftAsked']>()
  const calls = { draftBase, draftTerms, approveDraft, draftAsked }
  const channel = { calls, device, signal: new AbortController().signal }
  return { input, channel, calls, device, sign }
}

it('makes no signature at review, then signs exactly the approved words and whole document once', async () => {
  const { input, channel, sign, calls } = harness()
  const { step, offer } = await review(input, channel)
  expect(step).toBe('ready')
  expect(sign).not.toHaveBeenCalled()
  expect(calls.approveDraft).not.toHaveBeenCalled()
  const result = await confirmReview(input, offer!, channel)
  expect(result.step).toBe('signed')
  expect(sign).toHaveBeenCalledOnce()
  expect(sign).toHaveBeenCalledWith(signedText('root-approval', result.approval!))
  expect(result.approval).toMatchObject({ device: 'browser', words: await digestOf(lines), draft: await digestOf(offer!.draft.definition) })
  expect(calls.approveDraft).toHaveBeenCalledWith('studio', {
    draft: calls.draftTerms.mock.calls[0]![1], approval: { signer: 'browser', body: result.approval, signature: 'signature' },
  }, false)
})

it('does not send an old draft for wording or approval when the definition moves', async () => {
  const { input, channel, calls, sign } = harness()
  const later = { ...base, digest: 'b'.repeat(64) }
  calls.draftBase.mockResolvedValueOnce(later)
  expect(await review(input, channel)).toEqual({ step: 'outdated' })
  expect(calls.draftTerms).not.toHaveBeenCalled()
  const { offer } = await review(input, channel)
  calls.draftBase.mockResolvedValueOnce(later)
  expect((await confirmReview(input, offer!, channel)).step).toBe('outdated')
  expect(sign).not.toHaveBeenCalled()
  expect(calls.approveDraft).not.toHaveBeenCalled()
})

it('never signs another valid offer on the same base, even if the words and digest are correct for that offer', async () => {
  const { input, channel, calls, sign } = harness()
  const { offer } = await review(input, channel)
  const other = { ...input, changes: input.changes.slice(0, 3) }
  expect((await confirmReview(other, offer!, channel)).step).toBe('mismatch')
  const reordered = { ...input, changes: [input.changes[0]!, input.changes[2]!, input.changes[1]!, ...input.changes.slice(3)] }
  expect(draftOrg(base, reordered.changes, offer!.draft.definition.at).definition).toEqual(offer!.draft.definition)
  expect((await confirmReview(reordered, offer!, channel)).step).toBe('mismatch')
  expect(sign).not.toHaveBeenCalled()
  expect(calls.approveDraft).not.toHaveBeenCalled()
})

it('never posts a body with display-only replacements from the transport', async () => {
  const { input, channel, calls } = harness({ ...base, definition: { ...base.definition, ...{ asGiven: { label: 'Earlier' } } } })
  expect((await review(input, channel)).step).toBe('mismatch')
  expect(calls.draftTerms).not.toHaveBeenCalled()
})

it('checks the key, the complete device offer and every term again before signing', async () => {
  const { input, channel, calls, device, sign } = harness()
  const { offer } = await review(input, channel)
  const terms = offer!.terms
  device.mockResolvedValueOnce(undefined)
  expect((await confirmReview(input, offer!, channel)).step).toBe('noKey')
  for (const patch of [{ words: lines.slice(1) }, { draft: base.digest }, { custody: 'hardware' as const }]) {
    const altered = { ...offer!, terms: { ...terms, ...patch } }
    expect((await confirmReview(input, altered, channel)).step).not.toBe('signed')
  }
  expect(sign).not.toHaveBeenCalled()
  expect(calls.approveDraft).not.toHaveBeenCalled()
})

it('reports a refusal or an unknown outcome without ever repeating a write', async () => {
  for (const error of [new ApiError('No', 403), new Error('Disconnected')]) {
    const { input, channel, calls } = harness()
    const { offer } = await review(input, channel)
    calls.approveDraft.mockRejectedValueOnce(error)
    const result = await confirmReview(input, offer!, channel)
    expect(result.step).toBe(error instanceof ApiError ? 'failed' : 'unknown')
    expect(result.error).toBe(error)
    expect(calls.approveDraft).toHaveBeenCalledOnce()
  }
})

it('checks the newest version on a missing prompt and never repeats an approval', async () => {
  const { input, channel, calls } = harness({ ...base, presence: { machine: 'Studio', prompt: 'ready' } })
  const { offer } = await review(input, channel)
  const result = await confirmReview(input, offer!, channel)
  expect(result.step).toBe('waiting')
  calls.draftAsked.mockRejectedValue(new ApiError('Gone', 404))
  const where = () => poll(calls, input.base, result.approval!, channel.signal)
  expect(await where()).toEqual({ step: 'failed' })
  calls.draftBase.mockResolvedValueOnce({ ...base, definition: { ...offer!.draft.definition, label: 'Different' } })
  expect(await where()).toEqual({ step: 'outdated' })
  calls.draftBase.mockResolvedValueOnce({ ...base, definition: offer!.draft.definition })
  expect(await where()).toEqual({ step: 'signed' })
  expect(calls.approveDraft).toHaveBeenCalledOnce()
})

it('asks to check the device clock if it reads earlier than the current definition', async () => {
  const at = new Date(Date.now() + 60_000).toISOString()
  const { input, channel, calls } = harness({ ...base, definition: { ...base.definition, at } })
  expect(await review(input, channel)).toEqual({ step: 'clockBehind' })
  expect(calls.draftTerms).not.toHaveBeenCalled()
})
