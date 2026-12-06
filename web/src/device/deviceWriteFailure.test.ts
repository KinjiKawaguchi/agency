import { ApiError } from '../api/errors'
import { SignInExpiredError } from '../api/session'
import { en } from '../i18n/en'
import { deviceWriteFailure } from './deviceWriteFailure'

const HEAD = 'Could not add the device.'

describe('the line of a change of devices that failed', () => {
  it('says an answer of the node in the app’s words, with a refusal’s reason quoted', () => {
    expect(deviceWriteFailure(en, HEAD, new ApiError('node words', 503))).toBe(`${HEAD} ${en.app.couldNotAnswer}`)
    expect(deviceWriteFailure(en, HEAD, new ApiError('node words', 409))).toBe(`${HEAD} The node did not accept it: “node words”`)
  })

  it('says a node it could not reach as such, whatever fetch gave as its reason', () => {
    expect(deviceWriteFailure(en, HEAD, new TypeError('Failed to fetch'))).toBe(`${HEAD} ${en.app.unreachable}`)
  })

  it('says an ended sign-in in the banner’s words alone', () => {
    expect(deviceWriteFailure(en, HEAD, new SignInExpiredError())).toBe(en.app.signInExpired.message)
  })

  it('keeps a sentence the page stopped with, or the browser’s reason, as it is', () => {
    expect(deviceWriteFailure(en, HEAD, new Error('Browser is your only device in acme.'))).toBe(`${HEAD} Browser is your only device in acme.`)
    expect(deviceWriteFailure(en, HEAD, new DOMException('The operation failed.', 'OperationError'))).toBe(`${HEAD} The operation failed.`)
    expect(deviceWriteFailure(en, HEAD, 'not an error')).toBe(`${HEAD} not an error`)
  })
})
