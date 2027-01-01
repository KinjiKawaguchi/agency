import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { ApiError, FilesLostError } from './errors'
import { chatFailureText, failureText } from './failure'
import { SignInExpiredError } from './session'

const nodeWords = 'Only the owner reads it.'

describe('failureText', () => {
  for (const [language, t, expected] of [
    ['English', en, {
      signIn: 'Nothing can be shown until you sign in again.',
      unreachable: 'The node cannot be reached. Try again in a moment.',
      refused: 'The node did not give the answer.',
      other: 'The node could not answer just now. Try again in a moment.',
      lost: 'This part could not be loaded.',
    }],
    ['Japanese', ja, {
      signIn: 'サインインし直すまで、表示できる内容がありません。',
      unreachable: 'ノードに接続できません。少し待って、もう一度試してください。',
      refused: 'ノードは、答えを渡しませんでした。',
      other: 'ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。',
      lost: 'この部分を読み込めませんでした。',
    }],
  ] as const) {
    it(`says what happened in ${language}, without the node's words`, () => {
      expect(failureText(t, new SignInExpiredError())).toBe(expected.signIn)
      expect(failureText(t, new TypeError(nodeWords))).toBe(expected.unreachable)
      expect(failureText(t, new ApiError(nodeWords, 403))).toBe(expected.refused)
      expect(failureText(t, new ApiError(nodeWords, 503))).toBe(expected.other)

      for (const error of [new TypeError(nodeWords), new ApiError(nodeWords, 403), new ApiError(nodeWords, 503)]) {
        expect(failureText(t, error)).not.toContain(nodeWords)
      }
    })

    it(`does not take a file of the page that was lost for a node out of reach, in ${language}`, () => {
      expect(failureText(t, new FilesLostError())).toBe(expected.lost)
      expect(chatFailureText(t, new FilesLostError())).toBe(expected.lost)
      expect(chatFailureText(t, new TypeError(nodeWords))).toBe(t.app.pageLoad.unreachable)
    })

    it(`says the node could not answer in ${language} for a node too busy to answer, which asking again may mend, and a refusal for the rest of 4xx`, () => {
      for (const status of [408, 425, 429]) expect(failureText(t, new ApiError(nodeWords, status)), String(status)).toBe(expected.other)
      for (const status of [400, 401, 403, 404, 409, 413, 422]) expect(failureText(t, new ApiError(nodeWords, status)), String(status)).toBe(expected.refused)
    })
  }
})
