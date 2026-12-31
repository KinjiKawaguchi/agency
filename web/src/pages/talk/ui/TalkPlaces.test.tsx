import listSample from '../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import chartSample from '../../../../../testdata/orgchart.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const isChart = (path: string): boolean => /^\/api\/orgs\/[^/]+\/chart$/.test(path)
const labAgent = { ...listSample.agents[0], org: 'lab', team: 'research', teamLabel: 'Research', talkWith: 'scout', label: 'Scout' }

/** The talk page of a node with the charts, and the paths it was asked for. `answer` stands in for some of its answers. */
function open(options: Parameters<typeof createTestNode>[0], answer: (path: string) => Response | Promise<Response> | undefined = () => undefined, locale: 'en' | 'ja' = 'en', path = '/talk') {
  const node = createTestNode({ conversations: true, ...options })
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    asked.push(pathOf(request))
    return (await answer(pathOf(request))) ?? node.handle(request)
  })
  renderApp({ path, node, client, enrolled: true, locale })
  return Object.assign(asked, { node })
}
const placeOf = async (name: string): Promise<Element | null> => {
  const row = (await screen.findByRole('link', { name: `Open the conversation with ${name}` })).closest('li') as HTMLElement
  return row.querySelector('.talk-under')
}

describe('the groups of the list', () => {
  it.each([
    ['en', 'Agents', ['Recent', 'Other agents']],
    ['ja', 'エージェント', ['最近のチャット', 'ほかのエージェント']],
  ] as const)('are headed by their words, in %s, and the headings are not counted as agents', async (locale, name, headings) => {
    open({}, undefined, locale)
    const list = await screen.findByRole('list', { name })
    expect(within(list).getAllByRole('heading', { level: 2 }).map((one) => one.textContent)).toEqual(headings)
    expect(within(list).getAllByRole('listitem')).toHaveLength(3)
  })
})

describe('where an agent is in the organization', () => {
  it.each([
    ['en', 'Product', 'Open the conversation with Lead'],
    ['ja', 'プロダクト', 'Leadとのチャットを開く'],
  ] as const)('uses the same chart path below the name in the list and open chat in %s', async (locale, label, openLabel) => {
    const units = chartSample.units.map((unit) => unit.id === 'app' ? { ...unit, parent: 'product' } : unit.id === 'product' ? { ...unit, label } : unit)
    const asked = open({ chart: 'sample' }, (path) => isChart(path) ? json({ ...chartSample, units }) : undefined, locale, '/talk/acme/app/lead')
    const row = await screen.findByRole('link', { name: openLabel })
    const path = `${label} › App`
    await waitFor(() => expect(row.querySelector('.talk-under .participant-way')).toHaveAttribute('title', path))
    expect(row.querySelector('.talk-under')).toHaveTextContent(`${label}›App`)
    await waitFor(() => expect(document.querySelector('.talk-head .participant-way')).toHaveAttribute('title', path))
    expect(asked.filter(isChart)).toEqual(['/api/orgs/acme/chart'])
  })

  it('is said from the chart: the units above the team, then the team', async () => {
    open({ chart: 'sample' })
    await waitFor(async () => expect((await placeOf('Lead'))?.firstElementChild).toHaveAttribute('title', 'Product › Development › App'))
    expect((await placeOf('Designer'))?.firstElementChild).toHaveAttribute('title', 'Product › Development › Web')
  })

  it('starts with the org for an account that belongs to more than one, and a chart that is refused leaves the team’s name', async () => {
    open({ chart: 'sample', moreOrgs: true }, (path) => (path === '/api/conversations' ? json({ agents: [listSample.agents[0], labAgent], unavailable: [] }) : path === '/api/orgs/lab/chart' ? json({ error: 'refused' }, 403) : undefined))
    await waitFor(async () => expect((await placeOf('Lead'))?.firstElementChild?.getAttribute('title')).toMatch(/^Acme.* › Product › Development › App$/))
    expect(await placeOf('Scout')).toHaveTextContent(/^Lab\u203aResearch$/)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is the team’s name while the chart is read, and the list does not wait for it', async () => {
    const asked = open({ chart: 'sample' }, (path) => (isChart(path) ? new Promise<Response>(() => undefined) : undefined))
    await waitFor(() => expect(asked.some(isChart)).toBe(true))
    expect(await placeOf('Lead')).toHaveTextContent(/^App$/)
  })

  it('is read once for each org, however many of its agents are listed, and not again when a conversation is opened', async () => {
    const user = userEvent.setup()
    const asked = open({ chart: 'sample', moreOrgs: true }, (path) => (path === '/api/conversations' ? json({ agents: [...listSample.agents, labAgent], unavailable: [] }) : path === '/api/orgs/lab/chart' ? json({ error: 'refused' }, 403) : undefined))
    await waitFor(async () => expect((await placeOf('Lead'))?.firstElementChild?.getAttribute('title')).toMatch(/Development › App$/))
    await waitFor(() => expect(asked).toContain('/api/orgs/lab/chart'))
    await user.click(screen.getByRole('link', { name: 'Open the conversation with Scout' }))
    await waitFor(() => expect(asked.some((path) => path.endsWith('/conversations/scout'))).toBe(true))
    await user.click(screen.getByRole('link', { name: 'Open the conversation with Lead' }))
    await waitFor(() => expect(document.querySelector('.talk-head .participant-way')).not.toBeNull())
    expect(asked.filter(isChart).sort()).toEqual(['/api/orgs/acme/chart', '/api/orgs/lab/chart'])
  })

  it.each([403, 404, 500])('is the team’s name, with no word of a failure, where the chart is answered with %s', async (status) => {
    const asked = open({ chart: 'sample' }, (path) => (isChart(path) ? json({ error: 'no' }, status) : undefined))
    await waitFor(() => expect(asked.some(isChart)).toBe(true))
    expect(await placeOf('Lead')).toHaveTextContent(/^App$/)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is the team’s name for a team the chart does not have', async () => {
    open({ chart: 'sample' }, (path) => (path === '/api/conversations' ? json({ agents: [listSample.agents[0], { ...listSample.agents[1], team: 'gone', teamLabel: 'Gone' }], unavailable: [] }) : undefined))
    await waitFor(async () => expect((await placeOf('Lead'))?.firstElementChild).toHaveAttribute('title', 'Product › Development › App'))
    expect(await placeOf('SWE 1')).toHaveTextContent(/^Gone$/)
  })

  it('is not asked of a node that has no charts', async () => {
    const without = open({})
    expect(await placeOf('Lead')).toHaveTextContent(/^App$/)
    expect(without.some(isChart)).toBe(false)
  })

  it('asks for no chart while the list is still read', async () => {
    const asked = open({ chart: 'sample' }, (path) => (path === '/api/conversations' ? new Promise<Response>(() => undefined) : undefined))
    await waitFor(() => expect(asked).toContain('/api/conversations'))
    await screen.findByRole('heading', { level: 1, name: 'Talk' })
    expect(asked.some(isChart)).toBe(false)
  })
})

describe('where the agent of the open conversation is', () => {
  const OPEN = '/talk/acme/app/lead'
  const facts = () => document.querySelector('.talk-head .talk-facts')

  it('is said in its head from the chart, as in the list', async () => {
    open({ chart: 'sample' }, undefined, 'en', OPEN)
    await waitFor(() => expect(facts()?.querySelector('.participant-way')).toHaveAttribute('title', 'Product › Development › App'))
  })

  it('is the team’s name while the chart is read, and the conversation does not wait for it', async () => {
    const asked = open({ chart: 'sample' }, (path) => (isChart(path) ? new Promise<Response>(() => undefined) : undefined), 'en', OPEN)
    await screen.findByRole('list', { name: 'Conversation with Lead' })
    await waitFor(() => expect(asked.some(isChart)).toBe(true))
    expect(facts()).toHaveTextContent('Team App')
    expect(facts()?.querySelector('.participant-way')).toBeNull()
  })

  it('can be written to while the chart is read', async () => {
    const user = userEvent.setup()
    const asked = open({ chart: 'sample' }, (path) => (isChart(path) ? new Promise<Response>(() => undefined) : undefined), 'en', OPEN)
    await user.type(await screen.findByRole('textbox', { name: 'Message to Lead' }), 'Hello')
    await waitFor(() => expect(asked.some(isChart)).toBe(true))
    await waitFor(() => expect(screen.getByRole('button', { name: /^Send \(/ })).toBeEnabled())
    await user.click(screen.getByRole('button', { name: /^Send \(/ }))
    await waitFor(() => expect(asked.node.messages()).toHaveLength(1))
  })
})
