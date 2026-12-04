import { ApiError } from '../api/errors'
import type { SnapshotSource } from '../api/clientApi'
import { SignInExpiredError } from '../api/session'
import { nodeNotice } from './nodeNotice'

const LOCAL: SnapshotSource = { kind: 'local' }
const IDLE = '2026-12-03T10:00:00Z'
/** A copy whose last refresh worked. */
const fine = (fetchedAt: string): SnapshotSource => ({ kind: 'replica', fetchedAt, triedAt: IDLE })
/** A copy whose last refresh failed. */
const failed = (fetchedAt: string): SnapshotSource => ({ kind: 'replica', fetchedAt, triedAt: IDLE, error: 'The team’s node did not answer.' })
const NEVER_READ: SnapshotSource = { kind: 'replica', triedAt: IDLE }
const NEVER_READ_FAILED: SnapshotSource = { kind: 'replica', triedAt: IDLE, error: 'The team’s node did not answer.' }
const NETWORK = new TypeError('Failed to fetch')

const read = (sources: readonly SnapshotSource[], errors: { error?: Error; failing?: Error } = {}) =>
  nodeNotice({ teams: sources.map((source) => ({ source })), error: errors.error ?? null, failing: errors.failing ?? null })

describe('the line that says a copy failed to refresh, was not read, or that the node cannot be reached', () => {
  it('says nothing while no team has been read, and for teams of the node itself', () => {
    expect(read([])).toBeUndefined()
    expect(read([LOCAL, LOCAL])).toBeUndefined()
  })

  it('says nothing for a copy whose refresh worked, however old it is', () => {
    expect(read([fine('2026-12-03T09:59:00Z')])).toBeUndefined()
    expect(read([LOCAL, fine('2026-11-01T09:00:00Z'), fine('2026-12-03T09:00:00Z')])).toBeUndefined()
  })

  it('says a copy, with its time, when the refresh of a copy failed', () => {
    expect(read([LOCAL, failed('2026-12-03T09:00:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
  })

  it('gives the oldest time among the copies that failed, by the moment and not by the text, and not the time of one that is fine', () => {
    expect(read([failed('2026-12-03T09:00:00Z'), failed('2026-12-03T11:00:00+09:00'), failed('2026-12-03T08:30:00.5Z')])).toEqual({ kind: 'copy', since: '2026-12-03T11:00:00+09:00' })
    expect(read([fine('2026-11-01T09:00:00Z'), failed('2026-12-03T09:00:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
  })

  it('says not read yet for a copy with no time, unless a copy that failed has one', () => {
    expect(read([NEVER_READ, LOCAL])).toEqual({ kind: 'unread' })
    expect(read([NEVER_READ_FAILED])).toEqual({ kind: 'unread' })
    expect(read([NEVER_READ, fine('2026-12-03T09:00:00Z')])).toEqual({ kind: 'unread' })
    expect(read([NEVER_READ, failed('2026-12-03T09:00:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
  })

  it('says the node cannot be reached before a copy that failed or a team not read', () => {
    expect(read([failed('2026-12-03T09:00:00Z'), NEVER_READ], { error: NETWORK })).toEqual({ kind: 'offline' })
    expect(read([], { failing: NETWORK })).toEqual({ kind: 'offline' })
  })

  it('does not take the node’s own refusal or failure for a node that cannot be reached', () => {
    for (const status of [403, 404, 500, 503]) {
      expect(read([failed('2026-12-03T09:00:00Z')], { error: new ApiError('no', status) })).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
      expect(read([fine('2026-12-03T09:00:00Z')], { error: new ApiError('no', status) })).toBeUndefined()
    }
    expect(read([], { failing: new ApiError('not ready', 503) })).toBeUndefined()
  })

  it('leaves an expired sign-in to its own banner', () => {
    expect(read([], { error: new SignInExpiredError() })).toBeUndefined()
    expect(read([LOCAL], { failing: new SignInExpiredError() })).toBeUndefined()
  })
})
