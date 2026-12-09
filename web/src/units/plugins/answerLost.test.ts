import { ApiError } from '../../api/errors'
import { SignInExpiredError } from '../../api/session'
import { isAnswerLost } from './answerLost'

describe('a write whose answer is lost', () => {
  it.each([500, 502, 503, 504])('is one the node could not answer (%i): what became of the write is not known', (status) => {
    expect(isAnswerLost(new ApiError('x', status))).toBe(true)
  })

  it('is one that got no answer at all, or an answer this client cannot read', () => {
    expect(isAnswerLost(new TypeError('Failed to fetch'))).toBe(true)
    expect(isAnswerLost(new Error('The answer is not an attachment.'))).toBe(true)
  })

  it.each([400, 403, 404, 409, 413, 422])('is not a refusal (%i): that is an answer', (status) => {
    expect(isAnswerLost(new ApiError('x', status))).toBe(false)
  })

  it('is not an expired sign-in: the write was not taken', () => {
    expect(isAnswerLost(new SignInExpiredError())).toBe(false)
  })
})
