import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { ApiError } from './errors'
import { SignInExpiredError } from './session'
import { writeFailureKind, writeFailureTail, writeFailureText, writeTail } from './writeFailure'

const nodeWords = 'Only the owner reads it.'

describe('what kind a failed write was', () => {
  it.each([
    [undefined, 'unreachable'],
    [400, 'refused'],
    [409, 'refused'],
    [403, 'forbidden'],
    [404, 'gone'],
    [413, 'tooLarge'],
    [429, 'busy'],
    [408, 'couldNotAnswer'],
    [425, 'couldNotAnswer'],
    [500, 'couldNotAnswer'],
    [503, 'couldNotAnswer'],
    [599, 'couldNotAnswer'],
    [302, 'couldNotAnswer'],
    [399, 'couldNotAnswer'],
    [401, 'notAccepted'],
    [402, 'notAccepted'],
    [405, 'notAccepted'],
    [410, 'notAccepted'],
    [422, 'notAccepted'],
    [499, 'notAccepted'],
  ] as const)('is %s for the status %s', (status, kind) => {
    expect(writeFailureKind(status)).toBe(kind)
  })
})

describe.each([
  [
    'English',
    en,
    {
      unreachable: 'The node cannot be reached. Try again in a moment.',
      forbidden: 'The node does not allow this.',
      gone: 'It is no longer there. Open the page again to check.',
      tooLarge: 'This is too large for the node to take. Make it smaller.',
      busy: 'The node is limiting how fast it takes this. Wait a moment, then try again.',
      notAccepted: 'The node did not accept it.',
      couldNotAnswer: 'The node could not answer just now. Try again in a moment.',
      refused: `The node did not accept it: “${nodeWords}”`,
      signIn: 'Your sign-in expired. Reload to sign in again.',
      head: 'Not sent.',
      joined: (tail: string) => `Not sent. ${tail}`,
    },
  ],
  [
    'Japanese',
    ja,
    {
      unreachable: 'ノードに接続できません。少し待って、もう一度試してください。',
      forbidden: 'このノードでは、この操作は許されていません。',
      gone: '対象は、もうありません。開き直して、確かめてください。',
      tooLarge: '大きすぎて、ノードが受け取れません。小さくしてください。',
      busy: 'ノードが、受け付ける速さを抑えています。少し待って、もう一度試してください。',
      notAccepted: 'ノードが受け付けませんでした。',
      couldNotAnswer: 'ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。',
      refused: `ノードが受け付けませんでした: 「${nodeWords}」`,
      signIn: 'サインインの期限が切れました。再読み込みして、サインインし直してください。',
      head: '送れませんでした。',
      joined: (tail: string) => `送れませんでした。${tail}`,
    },
  ],
] as const)('what a failed write says, in %s', (_language, t, words) => {
  it('says what happened by what the node answered, in our words', () => {
    expect(writeTail(t, undefined, nodeWords)).toBe(words.unreachable)
    expect(writeTail(t, 403, nodeWords)).toBe(words.forbidden)
    expect(writeTail(t, 404, nodeWords)).toBe(words.gone)
    expect(writeTail(t, 413, nodeWords)).toBe(words.tooLarge)
    expect(writeTail(t, 429, nodeWords)).toBe(words.busy)
    for (const status of [408, 425, 500, 502, 503]) expect(writeTail(t, status, nodeWords), String(status)).toBe(words.couldNotAnswer)
    for (const status of [401, 405, 410, 415, 422]) expect(writeTail(t, status, nodeWords), String(status)).toBe(words.notAccepted)
  })

  it('shows the node’s own reason for a 400 and a 409, and for no other status', () => {
    for (const status of [400, 409]) expect(writeTail(t, status, nodeWords), String(status)).toBe(words.refused)
    for (const status of [undefined, 401, 403, 404, 408, 413, 422, 425, 429, 500, 503]) expect(writeTail(t, status, nodeWords), String(status)).not.toContain(nodeWords)
  })

  it('says that a refusal was not accepted when it came with no reason, and does not draw characters that reorder text', () => {
    expect(writeTail(t, 409, '')).toBe(words.notAccepted)
    expect(writeTail(t, 400, '  \n ')).toBe(words.notAccepted)
    expect(writeTail(t, 409, undefined)).toBe(words.notAccepted)
    expect(writeTail(t, 409, `only the ${String.fromCharCode(0x202e)}owner`)).toBe(t.app.writeRefused('only the ?owner'))
  })

  it('says the sentence of what was being done first and what happened after it, with no colon of its own', () => {
    expect(writeFailureText(t, words.head, new ApiError(nodeWords, 403))).toBe(words.joined(words.forbidden))
    expect(writeFailureText(t, words.head, new TypeError(nodeWords))).toBe(words.joined(words.unreachable))
    expect(writeFailureText(t, words.head, 'not an error')).toBe(words.joined(words.unreachable))
    expect(writeFailureText(t, words.head, new ApiError(nodeWords, 409))).toBe(words.joined(words.refused))
  })

  it('says a code it has words for in them, and leaves the node’s sentence out', () => {
    expect(writeTail(t, 409, nodeWords, 'budgetAlreadySet')).toBe(t.app.writeRefusal.budgetAlreadySet)
    expect(writeTail(t, 400, nodeWords, 'envelopeExpired')).toBe(t.app.writeRefusal.envelopeExpired)
    expect(writeFailureTail(t, new ApiError(nodeWords, 409, undefined, undefined, 'targetsFull'))).toBe(t.app.writeRefusal.targetsFull)
    expect(writeFailureText(t, words.head, new ApiError(nodeWords, 400, undefined, undefined, 'budgetAboveLimit'))).toBe(words.joined(t.app.writeRefusal.budgetAboveLimit))
    expect(writeTail(t, 409, nodeWords, 'budgetAlreadySet')).not.toContain(nodeWords)
  })

  it('quotes the node’s sentence for the codes that name no reason, for a code it does not know, and for the name of a property of an object', () => {
    for (const code of ['invalid', 'conflict', 'aCodeOfANewerNode', '', 'constructor', '__proto__', 'toString']) expect(writeTail(t, 409, nodeWords, code), code).toBe(words.refused)
    expect(writeTail(t, 400, nodeWords, undefined)).toBe(words.refused)
  })

  it('leaves the words of the status when a code comes with any other status than a 400 and a 409', () => {
    expect(writeTail(t, 403, nodeWords, 'budgetAlreadySet')).toBe(words.forbidden)
    expect(writeTail(t, 503, nodeWords, 'budgetAlreadySet')).toBe(words.couldNotAnswer)
    expect(writeTail(t, undefined, nodeWords, 'budgetAlreadySet')).toBe(words.unreachable)
  })

  it('leaves an expired sign-in to the words the banner says, with no sentence of the screen before them', () => {
    expect(writeFailureText(t, words.head, new SignInExpiredError())).toBe(t.app.signInExpired.message)
  })

  it('says only what happened, with no sentence of the screen, when a place has this line alone', () => {
    expect(writeFailureTail(t, new ApiError(nodeWords, 403))).toBe(words.forbidden)
    expect(writeFailureTail(t, new ApiError(nodeWords, 409))).toBe(words.refused)
    expect(writeFailureTail(t, new TypeError(nodeWords))).toBe(words.unreachable)
    expect(writeFailureTail(t, new SignInExpiredError())).toBe(t.app.signInExpired.message)
  })
})
