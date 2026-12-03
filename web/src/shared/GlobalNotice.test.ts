import { ApiError } from '../api/errors'
import { SignInExpiredError } from '../api/session'
import type { Team } from '../api/teams'
import { noticeOf, type NoticeState } from './GlobalNotice'

const copy = (fetchedAt?: string): Pick<Team, 'source'> => ({ source: { kind: 'replica', triedAt: '2026-12-03T00:00:00Z', ...(fetchedAt === undefined ? {} : { fetchedAt }) } })
const state = (overrides: Partial<NoticeState> = {}): NoticeState => ({ teams: [], isLoading: false, error: null, failing: null, ...overrides })

describe('noticeOf', () => {
  it('says nothing until the first read is complete', () => {
    expect(noticeOf(state({ isLoading: true, teams: [copy()] }))).toBeUndefined()
  })

  it('uses the oldest copy', () => {
    expect(noticeOf(state({ teams: [copy('2026-12-02T00:00:00Z'), copy('2026-12-01T00:00:00Z')] }))).toEqual({ kind: 'copy', fetchedAt: '2026-12-01T00:00:00Z' })
  })

  it('says when no replica has been read', () => {
    expect(noticeOf(state({ teams: [copy()] }))).toEqual({ kind: 'unread' })
  })

  it('puts an unreachable node ahead of a copy', () => {
    expect(noticeOf(state({ teams: [copy('2026-12-01T00:00:00Z')], failing: new TypeError('Network failed') }))).toEqual({ kind: 'offline' })
  })

  it('does not mistake a node refusal or expired sign-in for offline', () => {
    expect(noticeOf(state({ error: new ApiError('Not found', 404) }))).toBeUndefined()
    expect(noticeOf(state({ error: new SignInExpiredError() }))).toBeUndefined()
  })
})
