import type { DecisionEntry } from '../api/clientApi'
import { answerKey, wordsKey } from '../api/teams'
import type { OutboxEntry } from './entry'
import { keptKey, loggedKey } from './hiddenKeys'

const logged = (kind: 'answer' | 'judge', choice?: string) =>
  ({ id: 'e-1', org: 'acme', team: 'app', kind, target: 'app#7', ...(choice === undefined ? {} : { choice }) }) as DecisionEntry
const kept = (kind: 'answer' | 'judge', payload?: { text: string; choice?: string }) =>
  ({ kind: 'answer', itemKey: 'acme:app:r-1', envelope: { body: { kind, payload } } }) as unknown as OutboxEntry

describe('what a decision on its way takes off the pile', () => {
  const answered = (kind: string): string => answerKey({ org: 'acme', team: 'app' }, { kind, target: 'app#7' })

  it('keys apart the words of an answer the node holds, which are a comment on a request with options', () => {
    expect(loggedKey(logged('answer'))).toBe(wordsKey(answered('answer')))
    expect(loggedKey(logged('answer', 'a'))).toBe(answered('answer'))
  })

  it('takes a judgement the node holds as a judgement, with an option or in words', () => {
    expect(loggedKey(logged('judge'))).toBe(answered('judge'))
    expect(loggedKey(logged('judge', 'a'))).toBe(answered('judge'))
  })

  it('keys apart the words of an answer the browser keeps, and takes a choice or a judgement as its item', () => {
    expect(keptKey(kept('answer', { text: 'later' }))).toBe(wordsKey('acme:app:r-1'))
    expect(keptKey(kept('answer', { text: '', choice: 'a' }))).toBe('acme:app:r-1')
    expect(keptKey(kept('judge', { text: 'ok' }))).toBe('acme:app:r-1')
  })

  it('takes a kept entry read back without a payload as its item', () => {
    expect(keptKey(kept('answer'))).toBe('acme:app:r-1')
  })
})
