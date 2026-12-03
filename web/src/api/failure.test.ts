import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { ApiError } from './errors'
import { failureKind, failureSentence, failureText } from './failure'
import { MalformedAnswer } from './malformedAnswer'
import { SignInExpiredError } from './session'

/** A sentence the node would write: it is English, and it must never be on a screen. */
const PROBE = 'Only the owner reads it.'

const cases: ReadonlyArray<[string, Error, 'unreachable' | 'refused' | 'other']> = [
  ['no answer', new TypeError('Failed to fetch'), 'unreachable'],
  ['400', new ApiError(PROBE, 400), 'refused'],
  ['403', new ApiError(PROBE, 403), 'refused'],
  ['404', new ApiError(PROBE, 404), 'refused'],
  ['409', new ApiError(PROBE, 409), 'refused'],
  ['413', new ApiError(PROBE, 413), 'refused'],
  ['408', new ApiError(PROBE, 408), 'other'],
  ['429', new ApiError(PROBE, 429), 'other'],
  ['500', new ApiError(PROBE, 500), 'other'],
  ['503', new ApiError(PROBE, 503), 'other'],
  ['a redirect', new ApiError(PROBE, 302), 'other'],
  ['an answer that is not what the route promises', new ApiError(new MalformedAnswer('count').message, 503), 'other'],
]

const sentences = {
  en: { unreachable: 'The node cannot be reached.', refused: 'The node did not give the answer.', other: 'The node could not answer just now.', again: 'Try again in a moment.' },
  ja: { unreachable: 'ノードに接続できません。', refused: 'ノードは、答えを返しませんでした。', other: 'ノードがいま、答えを返せませんでした。', again: '少し待って、もう一度試してください。' },
} as const

describe.each([['en', en], ['ja', ja]] as const)('what a failed read says (%s)', (name, t) => {
  const words = sentences[name]

  it.each(cases)('%s is %s', (_what, error, kind) => {
    expect(failureKind(error)).toBe(kind)
    expect(failureSentence(t, error)).toBe(words[kind])
  })

  it('asks to try again only where asking again can change the answer', () => {
    const asked = (error: Error): boolean => failureText(t, error).includes(words.again)
    expect(asked(new TypeError('Failed to fetch'))).toBe(true)
    expect(asked(new ApiError(PROBE, 500))).toBe(true)
    expect(asked(new ApiError(PROBE, 429))).toBe(true)
    for (const status of [400, 401, 403, 404, 409, 413]) expect(asked(new ApiError(PROBE, status))).toBe(false)
    expect(failureSentence(t, new ApiError(PROBE, 500))).not.toContain(words.again)
  })

  it('never shows a sentence of the node, for any status or kind of failure', () => {
    for (const [, error] of cases) {
      expect(failureText(t, error)).not.toContain(PROBE)
      expect(failureSentence(t, error)).not.toContain(PROBE)
    }
    expect(failureText(t, new ApiError(PROBE, 401))).not.toContain(PROBE)
    expect(failureText(t, new TypeError(PROBE))).not.toContain(PROBE)
  })

  it('does not say that the node cannot be reached when the node answered', () => {
    for (const status of [400, 403, 404, 409, 500, 503, 302]) expect(failureText(t, new ApiError(PROBE, status))).not.toContain(words.unreachable)
  })

  it('says what the banner says for a sign-in that expired', () => {
    expect(failureText(t, new SignInExpiredError())).toBe(t.app.signInExpired.nothingToShow)
    expect(failureKind(new SignInExpiredError())).toBe('signIn')
  })

  it('has nothing to say of a call the page cancelled itself, which is not a failure', () => {
    const cancelled = new DOMException('The operation was aborted.', 'AbortError')
    expect(failureKind(cancelled)).toBe('cancelled')
    expect(failureText(t, cancelled)).toBe('')
    expect(failureSentence(t, cancelled)).toBe('')
  })
})

describe('the heads that a screen puts before a failure sentence', () => {
  /** Where a screen's own words come before the kind's sentence: none takes a reason, so no sentence of the node can be put into one. */
  const heads = (t: typeof en): ReadonlyArray<readonly [string, unknown]> => [
    ['loading.failed', t.loading.failed],
    ['overview.loadFailed', t.overview.loadFailed],
    ['desk.recent.unavailable', t.desk.recent.unavailable],
    ['history.moreFailed', t.history.moreFailed],
    ['notices.destinations.failed', t.notices.destinations.failed],
    ['costs.tokens.couldNotAnswer', t.costs.tokens.couldNotAnswer],
    ['evaluation.couldNotAnswer', t.evaluation.couldNotAnswer],
    ['evaluation.effort.couldNotAnswer', t.evaluation.effort.couldNotAnswer],
  ]

  it.each([['en', en], ['ja', ja]] as const)('are a sentence of their own, or ask for what the screen is about and nothing else (%s)', (_name, t) => {
    for (const [path, head] of heads(t as typeof en)) {
      if (path === 'loading.failed') expect((head as (what: string) => string).length, path).toBe(1)
      else expect(typeof head, path).toBe('string')
    }
  })
})
