import sample from '../../../testdata/client/tickets.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const ticketsTab = () => screen.queryByRole('link', { name: 'Tickets' })
const section = async (name: string) => within(await screen.findByRole('region', { name }))
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isTickets = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/tickets')

/** A node that lists the capability and answers its tickets read with `answer`. */
function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ tickets: true })
  return { node, client: createApiClient(async (request) => (isTickets(request) ? answer(request) : node.handle(request))) }
}

describe('the owner’s screen of all the work', () => {
  it('draws every epic with its children and every ticket in no epic, by the priority work is handed out in', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Tickets' })).toBeInTheDocument()
    const epics = await section('Epics')
    expect(epics.getByRole('heading', { level: 3, name: 'High' })).toBeInTheDocument()
    expect(epics.getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(epics.getByText('1 of 3 done')).toBeInTheDocument()
    expect(epics.getByText('Explain passkeys on the help page')).toBeInTheDocument()
    expect(epics.getAllByText('High, from its epic')).toHaveLength(2)
    expect(epics.getByText('Team Site')).toBeInTheDocument()
    expect(epics.getByText('acme/app#41')).toBeInTheDocument()
    expect(epics.getByText('held by bob')).toBeInTheDocument()
    const loose = await section('Tickets in no epic')
    const groups = loose.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)
    expect(groups).toEqual(['Deferred', 'No priority'])
    expect(loose.getAllByText('Not handed out', { exact: false })).toHaveLength(2)
  })

  it('names the teams whose tickets are not here, first, with the node’s reason', async () => {
    const { node, client } = answering(() => json({ ...sample, unavailable: [{ team: 'site', reason: 'the team’s node did not answer' }] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('site: the team’s node did not answer')).toBeInTheDocument()
    expect(screen.getByText('These teams’ tickets are not here:')).toBeInTheDocument()
  })

  it('shows the failure of a read, not an empty screen and not a count', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('No team reports a ticket.')).not.toBeInTheDocument()
    expect(screen.queryByText(/of \d+ done/)).not.toBeInTheDocument()
  })

  it('says nothing is reported when no team has a ticket, and draws no count it was not given', async () => {
    const { node, client } = answering(() => json({ ...sample, teams: [] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('No team reports a ticket.')).toBeInTheDocument()
    expect(screen.queryByText(/of \d+ done/)).not.toBeInTheDocument()
  })

  it('shows the finished epics when they are all there is, counting them, and not that no team reports a ticket', async () => {
    const team = structuredClone(sample.teams[0]) as unknown as { epics: Array<Record<string, unknown>>; withoutEpic: unknown[] }
    const base = team.epics[0] as { children: Array<Record<string, unknown>> } & Record<string, unknown>
    const done = (ref: string, title: string) => ({ ...base, ref, title, status: 'done', children: base.children.map((child) => ({ ...child, status: 'done' })) })
    team.epics = [done('app#1', 'The first web client'), done('app#2', 'The second web client')]
    team.withoutEpic = []
    const { node, client } = answering(() => json({ ...sample, teams: [team] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('Finished epics (2)')).toBeInTheDocument()
    expect(screen.queryByText('No team reports a ticket.')).not.toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Epics' })).toBeInTheDocument()
  })

  it('folds the finished epics after the priority groups and keeps a done epic with an open child among them', async () => {
    const team = structuredClone(sample.teams[0]) as unknown as { epics: Array<Record<string, unknown>> }
    const base = team.epics[0] as { children: Array<Record<string, unknown>> } & Record<string, unknown>
    const finished = { ...base, ref: 'app#1', title: 'The first web client', status: 'done', children: base.children.map((child) => ({ ...child, status: 'done' })) }
    const stillOpen = { ...base, ref: 'app#2', title: 'Closed with a child open', status: 'done' }
    team.epics = [finished, stillOpen]
    const { node, client } = answering(() => json({ ...sample, teams: [team] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    const fold = await screen.findByText('Finished epics (1)')
    const details = fold.closest('details') as HTMLDetailsElement
    expect(details.open).toBe(false)
    expect(within(details).getByText('The first web client')).not.toBeVisible()
    expect(screen.getAllByText('The first web client')).toHaveLength(1)
    const open = screen.getByText('Closed with a child open')
    expect(open.closest('details')).toBeNull()
    fold.click()
    await waitFor(() => expect(within(details).getByText('The first web client')).toBeVisible())
  })

  it('is in the menu, under the organization, for the owner', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    await section('Epics')
    await waitFor(() => expect(ticketsTab()).toBeInTheDocument())
    expect(ticketsTab()).toHaveAttribute('href', expect.stringContaining('/tickets'))
  })

  it('does not ask a node that does not list the capability, and has no entry in the menu', async () => {
    const node = createTestNode()
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('This node does not report tickets yet.')).toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/tickets'))).toBe(false)
    expect(ticketsTab()).not.toBeInTheDocument()
  })

  it('is in Japanese with the glossary’s words', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('heading', { level: 1, name: 'チケット' })).toBeInTheDocument()
    const epics = await section('エピック')
    expect(epics.getByRole('heading', { level: 3, name: '高' })).toBeInTheDocument()
    expect(epics.getByText('3 件中 1 件完了')).toBeInTheDocument()
    expect(epics.getAllByText('高(エピックから)')).toHaveLength(2)
  })
})
