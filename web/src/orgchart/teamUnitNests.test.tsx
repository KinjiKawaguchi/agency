import { screen, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { buildAreas } from './areas'
import { readOrgChart } from '../api/orgChartAnswers'

/** The chart of an org whose department of development is itself a team (it has a node) and still holds the teams under it, as the owner's org does since version 32. */
const chart = {
  org: 'acme',
  label: 'Acme',
  version: 32,
  shape: 2,
  head: 'owner',
  units: [
    { id: 'agency-dev', label: 'Agency 開発部', team: { node: 'https://node.example.com' }, holds: { people: 1, agents: 6 } },
    ...['seal', 'atlas', 'keel'].map((id) => ({ id, label: `${id} チーム`, parent: 'agency-dev', team: { node: 'https://node.example.com' }, holds: { people: 0, agents: 2 } })),
    { id: 'design', label: 'Design', parent: 'agency-dev', holds: { people: 0, agents: 1 } },
  ],
  members: [{ id: 'owner', label: 'Owner', kind: 'person', heads: [] }],
}

describe('a team that holds teams', () => {
  it('nests the teams under it in the areas, as the node gave them', () => {
    const areas = buildAreas(readOrgChart(chart))
    expect(areas.root.children.map((child) => child.id)).toEqual(['agency-dev'])
    expect(areas.root.children[0]?.children.map((child) => child.id)).toEqual(['seal', 'atlas', 'keel', 'design'])
  })

  it('draws the teams inside its box', async () => {
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/chart' ? new Response(JSON.stringify(chart), { status: 200, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org', node, client, enrolled: true })
    const outer = await screen.findByRole('region', { name: 'Agency 開発部' })
    for (const label of ['seal チーム', 'atlas チーム', 'keel チーム', 'Design']) expect(within(outer).getByRole('region', { name: label })).toBeInTheDocument()
  })
})
