// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { createApiClient } from '../../../../api/client'
import { ApiError } from '../../../../api/errors'
import { POLL_MS } from '../../../../api/queries'
import { projectsProgressQuery } from './projectsProgressQuery'

const answer = { org: 'acme', generatedAt: '2026-11-24T12:00:00Z', windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] }
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** What the read gives when the node answers `response`. */
function readWith(response: () => Response) {
  const query = projectsProgressQuery(createApiClient(async () => response()), 'acme')
  return (query.queryFn as () => Promise<unknown>)()
}
/** The query's timings, for a read that gave `data`, and is in `status`. */
function timingsOf(data: unknown, status: 'success' | 'error' = 'success') {
  const query = projectsProgressQuery(createApiClient(async () => json(answer)), 'acme')
  const state = { state: { data, status } } as never
  return { stale: (query.staleTime as (query: never) => number)(state), interval: (query.refetchInterval as (query: never) => number | false)(state) }
}

describe('the read of the progress of each project', () => {
  it('gives the answer as available', async () => {
    expect(await readWith(() => json(answer))).toEqual({ status: 'available', data: answer })
  })

  it.each([403, 404])('gives none when the node answers %i', async (status) => {
    expect(await readWith(() => json({ error: 'no' }, status))).toEqual({ status: 'none' })
  })

  it('fails on any other failure', async () => {
    await expect(readWith(() => json({ error: 'The node is down.' }, 503))).rejects.toBeInstanceOf(ApiError)
  })

  it('asks again on the poll while the node answers, and stops asking once it said none', () => {
    expect(timingsOf({ status: 'available', data: answer })).toEqual({ stale: POLL_MS, interval: POLL_MS })
    expect(timingsOf({ status: 'none' })).toEqual({ stale: Infinity, interval: false })
  })

  it('stops polling a read that failed with nothing read, and keeps polling one that failed after an answer', () => {
    expect(timingsOf(undefined, 'error').interval).toBe(false)
    expect(timingsOf({ status: 'available', data: answer }, 'error').interval).toBe(POLL_MS)
    expect(timingsOf(undefined, 'success').interval).toBe(POLL_MS)
  })

  it('keeps the read of one org apart from another', () => {
    const client = createApiClient(async () => json(answer))
    expect(projectsProgressQuery(client, 'acme').queryKey).not.toEqual(projectsProgressQuery(client, 'globex').queryKey)
  })
})
