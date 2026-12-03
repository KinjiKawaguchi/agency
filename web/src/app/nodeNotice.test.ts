import { ApiError } from '../api/errors'
import type { SnapshotSource } from '../api/clientApi'
import { SignInExpiredError } from '../api/session'
import { nodeNotice } from './nodeNotice'

const LOCAL: SnapshotSource = { kind: 'local' }
const copy = (fetchedAt: string): SnapshotSource => ({ kind: 'replica', fetchedAt, triedAt: '2026-12-03T10:00:00Z' })
const NEVER_READ: SnapshotSource = { kind: 'replica', triedAt: '2026-12-03T10:00:00Z' }
const NETWORK = new TypeError('Failed to fetch')

const read = (sources: readonly SnapshotSource[], errors: { error?: Error; failing?: Error } = {}) =>
  nodeNotice({ teams: sources.map((source) => ({ source })), error: errors.error ?? null, failing: errors.failing ?? null })

describe('the line that says what is shown is a copy, or that the node cannot be reached', () => {
  it('says nothing while no team has been read, and for teams of the node itself', () => {
    expect(read([])).toBeUndefined()
    expect(read([LOCAL, LOCAL])).toBeUndefined()
  })

  it('says a copy, with its time, while a team shown is a replica', () => {
    expect(read([LOCAL, copy('2026-12-03T09:00:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
  })

  it('says a copy even when the last try to refresh it did not fail', () => {
    expect(read([copy('2026-12-03T09:59:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:59:00Z' })
  })

  it('gives the oldest time when several teams are copies, by the moment and not by the text', () => {
    expect(read([copy('2026-12-03T09:00:00Z'), copy('2026-12-03T11:00:00+09:00'), copy('2026-12-03T08:30:00.5Z')])).toEqual({ kind: 'copy', since: '2026-12-03T11:00:00+09:00' })
  })

  it('says not read yet only when no replica has a time', () => {
    expect(read([NEVER_READ, LOCAL])).toEqual({ kind: 'unread' })
    expect(read([NEVER_READ, copy('2026-12-03T09:00:00Z')])).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
  })

  it('says the node cannot be reached before a copy or a team not read', () => {
    expect(read([copy('2026-12-03T09:00:00Z'), NEVER_READ], { error: NETWORK })).toEqual({ kind: 'offline' })
    expect(read([], { failing: NETWORK })).toEqual({ kind: 'offline' })
  })

  it('does not take the node’s own refusal or failure for a node that cannot be reached', () => {
    for (const status of [403, 404, 500, 503]) {
      expect(read([copy('2026-12-03T09:00:00Z')], { error: new ApiError('no', status) })).toEqual({ kind: 'copy', since: '2026-12-03T09:00:00Z' })
    }
    expect(read([], { failing: new ApiError('not ready', 503) })).toBeUndefined()
  })

  it('leaves an expired sign-in to its own banner', () => {
    expect(read([], { error: new SignInExpiredError() })).toBeUndefined()
    expect(read([LOCAL], { failing: new SignInExpiredError() })).toBeUndefined()
  })
})
