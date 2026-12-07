import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../../../api/client'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample', activity: true }), enrolled: true })
const json = (body: unknown): Response => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })

/** The same node with a second team, `web`, in the org, which answers the view of the app team under its own name: a unit with two teams under it. */
function openWithTwoTeams(path: string) {
  const node = createTestNode({ chart: 'sample', activity: true })
  const client = createApiClient(async (request) => {
    const url = new URL(request.url, 'http://mock.local').pathname
    if (url === '/api/me') {
      const me = (await (await node.handle(request)).json()) as { orgs: Array<{ id: string; teams: Array<{ id: string; label: string }> }> }
      return json({ ...me, orgs: me.orgs.map((org) => (org.id === 'acme' ? { ...org, teams: [...org.teams, { ...org.teams[0], id: 'web', label: 'Web' }] } : org)) })
    }
    if (url === '/api/orgs/acme/teams/web/view') {
      const app = (await (await node.handle(new Request(request.url.replace('/teams/web/', '/teams/app/'), request))).json()) as { view: Record<string, unknown> }
      return json({ ...app, view: { ...app.view, team: 'web', label: 'Web' } })
    }
    return node.handle(request)
  })
  return renderApp({ path, locale: 'en', node, client, enrolled: true })
}
const lanes = (): Record<string, string[]> =>
  Object.fromEntries([...document.querySelectorAll('.us-lane:not(.us-blocked)')].map((lane) => [lane.querySelector('.us-lane-h')?.textContent ?? '', [...lane.querySelectorAll('.us-name')].map((name) => name.firstChild?.textContent ?? '')]))

describe('the participants on the 状態 tab of a unit', () => {
  it('lists the people and agents of the unit’s teams by state, the ones who wait for the viewer first', async () => {
    open('/org/acme/app?tab=state')
    await screen.findByText('Participants')
    await waitFor(() => expect(Object.keys(lanes())).toEqual(['Needs your answer', 'Working', 'Waiting', 'Away']))
    expect(lanes()).toEqual({ 'Needs your answer': ['Backend'], Working: ['Lead'], Waiting: ['Frontend'], Away: ['Docs'] })
  })

  it('says, for each team, how many are working and how many wait for the viewer, the latter a link to the requests of that team', async () => {
    open('/org/acme/app?tab=state')
    expect(await screen.findByText('2 of 4 participants are working.')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: '1 is waiting for your answer.' })).toHaveAttribute('href', '/desk?team=acme%2Fapp')
  })

  it('lists the blocked work with its reason and since when, and says who holds it', async () => {
    open('/org/acme/app?tab=state')
    const blocked = (await screen.findByText('Blocked work')).closest('.us-blocked') as HTMLElement
    expect(within(blocked).getByText('Remove the old export format')).toBeInTheDocument()
    expect(within(blocked).getByText(/Needs a decision since Nov 23/)).toBeInTheDocument()
    expect(within(blocked).getByText(/Waiting on earlier work since Nov 24/)).toBeInTheDocument()
    expect(within(blocked).getAllByText(/Unassigned/).length).toBeGreaterThan(0)
  })

  it('names the team on each row only when the unit has several teams below it', async () => {
    open('/org/acme/app?tab=state')
    await screen.findByText('2 of 4 participants are working.')
    expect(document.querySelectorAll('.us-team')).toHaveLength(1)
    expect(document.querySelector('.us-lane .us-tag')).toBeNull()
  })

  it('names the team on each row, and has a line for each, when it has several', async () => {
    openWithTwoTeams('/org/acme/dev?tab=state')
    await waitFor(() => expect(document.querySelectorAll('.us-team')).toHaveLength(2))
    await waitFor(() => expect([...document.querySelectorAll('.us-lane .us-tag')].map((tag) => tag.textContent)).toContain('Web'))
  })

  it('says it in Japanese, with the words of the old participants page and the team’s label as it is', async () => {
    open('/org/acme/app?tab=state', 'ja')
    expect(await screen.findByText('メンバー 4 人のうち 2 人が作業中です。')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'メンバー 1 人があなたの返事を待っています。' })).toBeInTheDocument()
    expect(screen.getByText('あなたの返信待ち', { selector: '.us-lane-h' })).toBeInTheDocument()
    expect(screen.getByText('止まっている仕事')).toBeInTheDocument()
    expect(screen.getByText('App', { selector: '.us-team-name' })).toBeInTheDocument()
    expect(screen.queryByText(/チーム$/, { selector: '.us-team-name' })).toBeNull()
  })

  it('says a unit with no team under it has none to list, and draws no lane and no blocked work', async () => {
    open('/org/acme/studio?tab=state')
    expect(await screen.findByText('No team of this unit lists a participant.')).toBeInTheDocument()
    expect(document.querySelector('.us-lane')).toBeNull()
    expect(screen.queryByText('Blocked work')).toBeNull()
  })
})
