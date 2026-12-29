// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApiClient } from './client'
import { createQueryClient } from './queryClient'
import { meQuery, teamQuery } from './queries'
import type { TeamSnapshot } from './clientApi'

const fixture = (file: string) => JSON.parse(readFileSync(resolve(process.cwd(), '..', 'testdata', file), 'utf8'))
const sample: TeamSnapshot = fixture('client/team-snapshot-local.json')
const grouped = {
  ...sample,
  mine: ['r-1'],
  held: { 'r-2': { at: '2026-12-01T12:00:00Z' } },
  inTalk: { 'r-3': { isUnread: true } },
  changed: ['r-1'],
}
const { inTalk, held, changed, ...plain } = grouped

async function asGuest(groups: boolean, snapshot: TeamSnapshot) {
  const client = createQueryClient([])
  const calls: string[] = []
  const guest = { ...fixture('client/me-member.json'), guest: { org: 'acme', member: 'guest' }, ...(groups ? { supportsRequestGroups: true } : {}) }
  const api = createApiClient(async (request) => {
    const { pathname, search } = new URL(request.url)
    calls.push(pathname + search)
    return Response.json(pathname === '/api/me' ? guest : snapshot)
  })
  await client.fetchQuery(meQuery(api))
  const answer = await client.fetchQuery(teamQuery(api, 'acme', 'app'))
  expect(client.getQueryData(['about'])).toBeUndefined()
  expect(calls).toEqual(['/api/me', '/api/orgs/acme/teams/app/view' + (groups ? '?holds=apart&talk=apart' : '')])
  if (answer.status !== 'ready') throw new Error('expected a readable team')
  return answer.team
}

it('reads both groups for a guest from the viewer flag alone', async () => {
  const team = await asGuest(true, grouped)
  expect(team.hasGroups).toBe(true)
  expect(team.mine).toEqual(new Set(['r-1']))
  expect(team.inTalk?.get('r-3')).toEqual(inTalk?.['r-3'])
  expect(team.held?.get('r-2')).toEqual(held?.['r-2'])
  expect(team.changed).toEqual(new Set(changed))
})

it.each([
  { label: 'missing', snapshot: plain },
  { label: 'empty', snapshot: { ...plain, held: {}, inTalk: {}, changed: [] } },
])('still offers a hold with $label groups on a supporting node', async ({ snapshot }) => {
  const team = await asGuest(true, snapshot)
  expect(team.hasGroups).toBe(true)
  expect(team.held?.size ?? 0).toBe(0)
  expect(team.inTalk?.size ?? 0).toBe(0)
  expect(team.mine).toEqual(new Set(['r-1']))
})

it.each([plain, grouped])('uses the ordinary list for a guest whose node does not say it supports both groups', async (snapshot) => {
  const team = await asGuest(false, snapshot)
  expect(team.hasGroups).not.toBe(true)
  expect(team.held).toBeUndefined()
  expect(team.inTalk).toBeUndefined()
  expect(team.changed).toBeUndefined()
})
