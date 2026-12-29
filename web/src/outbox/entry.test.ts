import type { Envelope, Signed } from '../api/clientApi'
import { afterFailure, backoffMs, classify, dueEntries, kindOfEnvelope, MESSAGE_TRIED_FOR_MS, nextDueAt, priorityKey, sendAgain, ticketKey, type KeptDecision, type KeptMessage } from './entry'

const envelope = { body: { id: 'e-1' }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>
const entry = (overrides: Partial<KeptDecision> = {}): KeptDecision => ({
  kind: 'answer', id: 'e-1', org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: null }, envelope, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})
const NOW = Date.parse('2026-11-27T01:00:00Z')

describe('the wait before the next try', () => {
  it('is 5 seconds, 15 seconds, a minute, 5 minutes, and 5 minutes after that', () => {
    expect([1, 2, 3, 4, 5, 6, 40].map(backoffMs)).toEqual([5_000, 15_000, 60_000, 300_000, 300_000, 300_000, 300_000])
    expect(backoffMs(0)).toBe(5_000)
  })
})

describe('how a try that did not take ends', () => {
  it('is tried again for no answer, a busy node, a 408, a 425 and a 429', () => {
    expect(classify({ message: 'Failed to fetch', isNetwork: true })).toEqual({ kind: 'retry', reason: 'Failed to fetch' })
    for (const status of [500, 502, 503, 504, 408, 425, 429]) expect(classify({ status, message: 'busy' }).kind, String(status)).toBe('retry')
  })

  it('is stopped, with the node’s own words, for a refusal that will not change: 400, 401, 403, 404, 409 and the rest of the 4xx', () => {
    for (const status of [400, 401, 403, 404, 409, 410, 422]) expect(classify({ status, message: 'the team’s node refused: no such request' }), String(status)).toEqual({ kind: 'stop', reason: 'the team’s node refused: no such request', status })
  })

  it('waits for the sign-in when it has ended, and says nothing of why', () => {
    expect(classify({ message: 'x', isSignIn: true })).toEqual({ kind: 'sign-in' })
  })

  it('takes a Retry-After of a 503, in seconds, up to an hour', () => {
    expect(classify({ status: 503, message: 'full', retryAfterSeconds: 90 })).toEqual({ kind: 'retry', reason: 'full', status: 503, retryAfterMs: 90_000 })
    expect(classify({ status: 503, message: 'full', retryAfterSeconds: 999_999 })).toMatchObject({ retryAfterMs: 3_600_000 })
    expect(classify({ status: 503, message: 'full' })).not.toHaveProperty('retryAfterMs')
  })
})

describe('a kept decision after a try', () => {
  it('waits for the next try: one more attempt, the time, and why; the envelope is the same', () => {
    const after = afterFailure(entry(), { kind: 'retry', reason: 'Failed to fetch' }, NOW)
    expect(after).toMatchObject({ attempts: 1, phase: 'retrying', reason: 'Failed to fetch', nextAt: '2026-11-27T01:00:05.000Z' })
    expect((after as KeptDecision).envelope).toBe(envelope)
    expect(afterFailure(after, { kind: 'retry', reason: 'again' }, NOW + 5_000)).toMatchObject({ attempts: 2, nextAt: '2026-11-27T01:00:20.000Z' })
  })

  it('waits at least as long as the node asked, and never less than its own backoff', () => {
    expect(afterFailure(entry(), { kind: 'retry', reason: 'full', retryAfterMs: 60_000 }, NOW).nextAt).toBe('2026-11-27T01:01:00.000Z')
    expect(afterFailure(entry(), { kind: 'retry', reason: 'full', retryAfterMs: 1_000 }, NOW).nextAt).toBe('2026-11-27T01:00:05.000Z')
  })

  it('stops for a refusal, keeps the reason, and has no next time', () => {
    const after = afterFailure(entry({ phase: 'retrying', nextAt: '2026-11-27T01:00:05.000Z', attempts: 2 }), { kind: 'stop', reason: 'refused' }, NOW)
    expect(after).toMatchObject({ phase: 'failed', reason: 'refused', attempts: 3 })
    expect(after).not.toHaveProperty('nextAt')
  })

  it('keeps the status of the answer that stopped it or made it wait, and drops it when it is tried again with none', () => {
    const stopped = afterFailure(entry(), classify({ status: 403, message: 'refused' }), NOW)
    expect(stopped).toMatchObject({ phase: 'failed', status: 403 })
    expect(sendAgain(stopped)).not.toHaveProperty('status')
    expect(afterFailure(stopped, { kind: 'retry', reason: 'no answer' }, NOW)).not.toHaveProperty('status')
    expect(classify({ status: 503, message: 'busy' })).toMatchObject({ kind: 'retry', status: 503 })
    expect(classify({ message: 'Failed to fetch', isNetwork: true })).not.toHaveProperty('status')
    expect(afterFailure(stopped, classify({ status: 429, message: 'slow down' }), NOW)).toMatchObject({ phase: 'retrying', status: 429 })
    expect(afterFailure(entry(), { kind: 'stop', reason: 'no status here' }, NOW)).not.toHaveProperty('status')
  })

  it('keeps the code of the refusal that stopped it or made it wait, as it keeps the status, and drops it when it is tried again with none', () => {
    const stopped = afterFailure(entry(), classify({ status: 409, message: 'the unit has that budget', code: 'budgetAlreadySet' }), NOW)
    expect(stopped).toMatchObject({ phase: 'failed', status: 409, code: 'budgetAlreadySet' })
    expect(sendAgain(stopped)).not.toHaveProperty('code')
    expect(afterFailure(stopped, classify({ status: 503, message: 'busy' }), NOW)).not.toHaveProperty('code')
    expect(afterFailure(stopped, { kind: 'retry', reason: 'no answer' }, NOW)).not.toHaveProperty('code')
    expect(afterFailure(entry(), classify({ status: 409, message: 'no code from an older node' }), NOW)).not.toHaveProperty('code')
    expect(classify({ status: 409, message: 'x', code: 'kpiExists' })).toEqual({ kind: 'stop', reason: 'x', status: 409, code: 'kpiExists' })
    expect(classify({ status: 429, message: 'x', code: 'kpiExists' })).toMatchObject({ kind: 'retry', code: 'kpiExists' })
    expect(classify({ message: 'Failed to fetch', isNetwork: true, code: 'kpiExists' })).not.toHaveProperty('code')
  })

  it('names the decisions that set a priority, by the kind of the envelope, and keys them apart from a request’s', () => {
    expect(kindOfEnvelope(envelope)).toBe('answer')
    expect(kindOfEnvelope({ ...envelope, body: { ...envelope.body, kind: 'judge' } } as unknown as Signed<Envelope>)).toBe('answer')
    expect(kindOfEnvelope({ ...envelope, body: { ...envelope.body, kind: 'prioritize' } } as unknown as Signed<Envelope>)).toBe('priority')
    expect(priorityKey('acme', 'app', 'app#12')).toBe('priority:acme:app:app#12')
  })

  it('names the decisions that make a ticket by the kind of the envelope, and keys them by their own id, apart from a request’s and a priority’s', () => {
    expect(kindOfEnvelope({ ...envelope, body: { ...envelope.body, kind: 'createTicket' } } as unknown as Signed<Envelope>)).toBe('ticket')
    expect(ticketKey('acme', 'app', 'e-1')).toBe('ticket:acme:app:e-1')
    expect(ticketKey('acme', 'app', 'e-1')).not.toBe(priorityKey('acme', 'app', 'e-1'))
  })

  it('stays as it was while the sign-in is gone: no attempt is counted', () => {
    expect(afterFailure(entry({ attempts: 1 }), { kind: 'sign-in' }, NOW)).toMatchObject({ attempts: 1, phase: 'sending' })
  })

  it('is sent again at once by the owner, whatever it waited for, with the reason of the last try kept until the next', () => {
    const again = sendAgain(entry({ phase: 'failed', reason: 'refused', attempts: 3 }))
    expect(again).toMatchObject({ phase: 'sending', reason: 'refused', attempts: 3 })
    expect(sendAgain(entry({ phase: 'retrying', nextAt: '2026-11-27T05:00:00Z' }))).not.toHaveProperty('nextAt')
  })

  it('does not change the entry it is given', () => {
    const before = entry()
    afterFailure(before, { kind: 'stop', reason: 'x' }, NOW)
    sendAgain(before)
    expect(before).toEqual(entry())
  })
})

describe('which kept decisions are due', () => {
  // Each answers a request of its own, so that none waits for another (answerOrder.test.tsx has those that do).
  const of = (id: string, overrides: Partial<KeptDecision> = {}): KeptDecision => entry({ id, itemKey: `acme:app:${id}`, ...overrides })
  const entries = [of('a'), of('b', { phase: 'retrying', nextAt: '2026-11-27T01:00:05.000Z' }), of('c', { phase: 'failed' }), of('d', { phase: 'retrying', nextAt: '2026-11-27T01:00:00.000Z' })]

  it('are those on their way and not in flight, and those whose time has come; never one that failed', () => {
    expect(dueEntries(entries, new Set(), NOW).map((one) => one.id)).toEqual(['a', 'd'])
    expect(dueEntries(entries, new Set(), NOW + 5_000).map((one) => one.id)).toEqual(['a', 'b', 'd'])
    expect(dueEntries(entries, new Set(['a']), NOW).map((one) => one.id)).toEqual(['d'])
  })

  it('takes a waiting entry with no time, or one that is not a time, as due at once, never left waiting for nothing', () => {
    const odd = [of('x', { phase: 'retrying' }), of('y', { phase: 'retrying', nextAt: 'soon' })]
    expect(dueEntries(odd, new Set(), NOW).map((one) => one.id)).toEqual(['x', 'y'])
  })

  it('is, for the timer, the earliest time a waiting one is due; nothing when none waits or the time is not one', () => {
    expect(nextDueAt(entries)).toBe(Date.parse('2026-11-27T01:00:00.000Z'))
    expect(nextDueAt([entry(), entry({ phase: 'failed' })])).toBeUndefined()
    expect(nextDueAt([entry({ phase: 'retrying', nextAt: 'soon' })])).toBeUndefined()
  })
})

describe('a message the home node does not take', () => {
  const message = (overrides: Partial<KeptMessage> = {}): KeptMessage => ({
    kind: 'message', id: 'm-1', org: 'acme', team: 'app', itemKey: 'message:acme:app:m-1', itemTitle: 'Message to Lead', text: 'Hello', draft: { text: 'Hello', choice: null },
    signed: { body: { id: 'm-1' }, signer: 'alice', signature: 'sig' } as unknown as KeptMessage['signed'], talkWith: 'lead', agentLabel: 'Lead', createdAt: new Date(NOW - MESSAGE_TRIED_FOR_MS).toISOString(), attempts: 3, phase: 'retrying', ...overrides,
  })

  it('is tried for an hour from when it was written, and waits for the next try before that', () => {
    const early = message({ createdAt: new Date(NOW - MESSAGE_TRIED_FOR_MS + 1).toISOString() })
    expect(afterFailure(early, { kind: 'retry', reason: 'Failed to fetch' }, NOW)).toMatchObject({ phase: 'retrying', attempts: 4 })
    expect(afterFailure(early, { kind: 'retry', reason: 'Failed to fetch' }, NOW)).not.toHaveProperty('isUnreachable')
  })

  it('stops, as not reached, when a try ends in the hour that has passed: no next time, and the reason of the last try kept', () => {
    const after = afterFailure(message({ nextAt: new Date(NOW).toISOString() }), { kind: 'retry', reason: 'Failed to fetch' }, NOW)
    expect(after).toMatchObject({ phase: 'failed', attempts: 4, reason: 'Failed to fetch', isUnreachable: true })
    expect(after).not.toHaveProperty('nextAt')
    expect(MESSAGE_TRIED_FOR_MS).toBe(3_600_000)
  })

  it('does the same for a busy node that is asked again, and not for a refusal, which is a refusal with the node’s reason', () => {
    expect(afterFailure(message(), classify({ status: 503, message: 'busy' }), NOW)).toMatchObject({ phase: 'failed', isUnreachable: true })
    const refused = afterFailure(message(), classify({ status: 403, message: 'refused' }), NOW)
    expect(refused).toMatchObject({ phase: 'failed', status: 403, reason: 'refused' })
    expect(refused).not.toHaveProperty('isUnreachable')
  })

  it('is no rule for a decision, which stays waiting for as long as it takes', () => {
    const old = entry({ createdAt: new Date(NOW - 10 * MESSAGE_TRIED_FOR_MS).toISOString(), phase: 'retrying' })
    expect(afterFailure(old, { kind: 'retry', reason: 'Failed to fetch' }, NOW)).toMatchObject({ phase: 'retrying' })
  })

  it('is sent again from the owner without the mark, and waits again if the node still does not answer in the hour that was given', () => {
    const stopped = afterFailure(message(), { kind: 'retry', reason: 'Failed to fetch' }, NOW)
    expect(sendAgain(stopped)).toMatchObject({ phase: 'sending' })
    expect(sendAgain(stopped)).not.toHaveProperty('isUnreachable')
  })
})
