import { screen } from '@testing-library/react'
import { createApiClient } from '../api/client'
import type { Me } from '../api/clientApi'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** A node that names its teams in the definition (`GET /api/me`) as the org does, while the teams' own runtimes call themselves by their ids. */
function namedBy(labels: Record<string, string>) {
  const node = createTestNode()
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/me') return answer
    const me = (await answer.json()) as Me
    const orgs = me.orgs.map((org) => ({ ...org, teams: org.teams.map((team) => ({ ...team, label: labels[team.id] ?? team.label })) }))
    return new Response(JSON.stringify({ ...me, orgs }), { status: 200, headers: { 'content-type': 'application/json' } })
  })
  return { node, client }
}

describe('the name of a team', () => {
  it('is the one its org gives it, not the one its runtime calls itself by, on the screen of the participants', async () => {
    const { node, client } = namedBy({ app: 'リクエスト画面開発チーム' })
    renderApp({ path: '/people', node, client, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'リクエスト画面開発チーム team' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: 'App team' })).not.toBeInTheDocument()
  })

  it('is the one its org gives it on the desk too, where a request says which team it is of', async () => {
    const { node, client } = namedBy({ app: 'リクエスト画面開発チーム' })
    renderApp({ path: '/desk', node, client, enrolled: true })
    const card = await screen.findByRole('option', { name: /Add a second frontend agent/ })
    expect(card).toHaveTextContent('リクエスト画面開発チーム')
    expect(card).not.toHaveTextContent('App')
  })
})
