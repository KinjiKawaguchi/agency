import type { WebPushState } from '../../model/useWebPush'
import { browserNotices } from './browserNotices'

const on = (delivery: Extract<WebPushState, { kind: 'on' }>['delivery'] = { kind: 'unknown' }): Extract<WebPushState, { kind: 'on' }> => ({ kind: 'on', id: 'one', delivery })
const off: WebPushState = { kind: 'off' }
const error = new Error('no')
const allowed = { support: 'granted', isOn: false } as const
const byPage = { support: 'granted', isOn: true } as const

describe('what the switch of this browser says, and the one that hangs from it', () => {
  it.each([
    ['nothing of either way', allowed, off, { isOn: false, closed: { isOn: false } }],
    ['both ways', byPage, on(), { isOn: true, closed: { isOn: true } }],
    ['the push service alone, turned on before there was a switch for both', allowed, on(), { isOn: true, closed: { isOn: true } }],
    ['the open page alone, where the push service could tell too', byPage, off, { isOn: true, closed: { isOn: false } }],
    ['the open page, where the browser has no push service', byPage, { kind: 'unsupported' }, { isOn: true, remark: 'onlyOpen' }],
    ['the open page, where the node has no Web Push', byPage, { kind: 'unavailable' }, { isOn: true, remark: 'onlyOpen' }],
    ['nothing, where the node has no Web Push', allowed, { kind: 'unavailable' }, { isOn: false }],
    ['a subscription made with a key the node no longer has', byPage, { kind: 'stale' }, { isOn: true, closed: { isOn: true, remark: { kind: 'stale' } } }],
    ['a push service that could not be turned on', byPage, { kind: 'failed', during: 'on', error }, { isOn: true, closed: { isOn: false, remark: { kind: 'notOn', error } } }],
    ['a push service that could not be turned off', allowed, { kind: 'failed', during: 'off', error }, { isOn: true, closed: { isOn: true, remark: { kind: 'notOff', error } } }],
  ] as const)('stand as they should for %s', (_, os, state, expected) => {
    expect(browserNotices(os, { state, changingTo: undefined })).toEqual({ kind: 'known', canChange: true, ...expected })
  })

  it('name the last notice the push service did not take and whose service it is, and nothing of one it took', () => {
    const failure = { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' }
    const failing = on({ kind: 'failing', failure })
    expect(browserNotices(byPage, { state: failing, changingTo: undefined })).toMatchObject({ closed: { isOn: true, remark: { kind: 'late', failure } } })
    expect(browserNotices(byPage, { state: { ...failing, company: 'Mozilla' }, changingTo: undefined })).toMatchObject({ closed: { remark: { kind: 'late', failure, company: 'Mozilla' } } })
    expect(browserNotices(byPage, { state: on({ kind: 'taken', at: failure.at }), changingTo: undefined })).toEqual({ kind: 'known', isOn: true, canChange: true, closed: { isOn: true } })
  })

  it('cannot be turned where the browser refuses, whichever of the two says so, or has no notifications', () => {
    const blocked = { kind: 'known', isOn: false, canChange: false, remark: 'blocked' }
    expect(browserNotices({ support: 'denied', isOn: false }, { state: on(), changingTo: undefined })).toEqual(blocked)
    expect(browserNotices(allowed, { state: { kind: 'denied' }, changingTo: undefined })).toEqual(blocked)
    expect(browserNotices({ support: 'unsupported', isOn: false }, { state: { kind: 'loading' }, changingTo: undefined })).toEqual({ ...blocked, remark: 'unsupported' })
  })

  it('say nothing of on or off until it is read, nor when it could not be', () => {
    expect(browserNotices(byPage, { state: { kind: 'loading' }, changingTo: undefined })).toEqual({ kind: 'loading' })
    expect(browserNotices(byPage, { state: { kind: 'failed', during: 'read', error }, changingTo: undefined })).toEqual({ kind: 'unread', error })
  })

  it('stand where they were put while it changes, with no remark on how it stood before', () => {
    expect(browserNotices(byPage, { state: { kind: 'stale' }, changingTo: 'on' })).toEqual({ kind: 'known', isOn: true, canChange: true, closed: { isOn: true } })
    expect(browserNotices(allowed, { state: on(), changingTo: 'off' }), 'both turned off').toEqual({ kind: 'known', isOn: false, canChange: true, closed: { isOn: false } })
    expect(browserNotices(byPage, { state: on(), changingTo: 'off' }), 'only those of the time it is closed').toEqual({ kind: 'known', isOn: true, canChange: true, closed: { isOn: false } })
  })
})
