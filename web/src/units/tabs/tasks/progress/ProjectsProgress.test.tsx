import sample from '../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../../api/client'
import type { OrgChart } from '../../../../api/clientApi'
import { readTickets } from '../../../../api/ticketsAnswers'
import { createTestNode } from '../../../../test/testDevice'
import { TabProviders } from '../TabProviders'
import { TasksView } from '../TasksView'

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }
const answer = readTickets(sample)
const NOW = new Date('2026-11-24T12:00:00Z')
/** The paths the screen asked for, in order. */
const asked: string[] = []
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The projects of the tab on a node made with `options`; `progress` replaces the node's answer to the progress route when given. */
async function showProjects(options: Parameters<typeof createTestNode>[0], progress?: () => Response | Promise<Response>, locale: 'en' | 'ja' = 'en') {
  window.localStorage.clear()
  asked.length = 0
  const node = createTestNode({ moreOrgs: false, now: NOW, ...options })
  const client = createApiClient(async (request) => {
    asked.push(new URL(request.url).pathname)
    if (progress !== undefined && new URL(request.url).pathname.endsWith('/progress/projects')) return progress()
    return node.handle(request)
  })
  render(
    <TabProviders client={client} locale={locale}>
      <TasksView chart={chart} unit="top" answer={answer} />
    </TabProviders>,
  )
  await userEvent.setup().click(screen.getByRole('button', { name: /^(Projects|プロジェクト) 1$/ }))
}

const bars = () => screen.findByRole('region', { name: 'Progress of each project in the last 24 hours' })

afterEach(cleanup)

describe('the progress of each project on the tasks tab', () => {
  it('draws each project as a bar of its progress items, oldest on the left, with its total, its last move and its waiting pull requests', async () => {
    await showProjects({ projectProgress: true })
    const region = await bars()
    expect(within(region).getByText('1 project')).toBeInTheDocument()
    const row = within(within(region).getByRole('listitem'))
    expect(row.getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(row.getByText('app#10')).toBeInTheDocument()
    expect(row.getByText('6')).toBeInTheDocument()
    expect(row.getByText('20m ago')).toBeInTheDocument()
    expect(row.getByLabelText('Pull requests waiting: 1')).toBeInTheDocument()
    const parts = within(row.getByRole('group', { name: 'Sign in with a passkey: 6 progress items' })).getAllByRole('button')
    expect(parts.map((part) => part.getAttribute('aria-label'))).toEqual(['12–24 hours ago: 3 progress items', '3–5 hours ago: 1 progress item', 'In the last hour: 2 progress items'])
    expect(row.queryByRole('button', { name: 'No progress for 3 hours' })).not.toBeInTheDocument()
  })

  it('picks a window by a touch on its part, says what it holds, and clears it by the round button or a second touch', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true })
    const region = await bars()
    await user.click(within(region).getByRole('button', { name: '3–5 hours ago: 1 progress item' }))
    expect(within(region).getByRole('status')).toHaveTextContent('3–5 hours ago: 1 progress item in 1 project')
    expect(within(region).getByRole('button', { name: '3–5 hours ago: 1 progress item' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(within(region).getByRole('button', { name: 'Clear selection' }))
    expect(within(region).getByText('1 project')).toBeInTheDocument()
    await user.click(within(region).getByRole('button', { name: 'In the last hour: 2 progress items' }))
    await user.click(within(region).getByRole('button', { name: 'In the last hour: 2 progress items' }))
    expect(within(region).queryByRole('status')).not.toBeInTheDocument()
  })

  it('opens a project from its row', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true })
    await user.click(within(await bars()).getByRole('button', { name: 'Open Sign in with a passkey' }))
    expect(await screen.findByRole('button', { name: /^Back/ })).toBeInTheDocument()
  })

  it('says a project that has not moved for the stall hours in amber, with a ring that picks the stalled projects', async () => {
    const user = userEvent.setup()
    const late = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [{ team: 'app', project: 'app#10', counts: [0, 0, 1, 0, 0], lastAt: '2026-11-24T08:00:00Z', doneIn24Hours: 0 }], unavailable: [] }
    await showProjects({ projectProgress: true }, () => json(late))
    const region = await bars()
    expect(within(region).getByText('4h ago')).toHaveClass('pp-late')
    await user.click(within(region).getByRole('button', { name: 'No progress for 3 hours' }))
    expect(within(region).getByRole('status')).toHaveTextContent('1 project with no progress for 3 hours')
  })

  it('draws a project that did not move as an empty track with no last move in the windows', async () => {
    const still = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] }
    await showProjects({ projectProgress: true }, () => json(still))
    const row = within(within(await bars()).getByRole('listitem'))
    expect(row.getByRole('img', { name: 'Sign in with a passkey: 0 progress items' })).toBeInTheDocument()
    expect(row.getByText('More than 24 hours ago')).toHaveClass('pp-late')
  })

  it('says a team whose progress was not read, and draws no count for it', async () => {
    const unread = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [{ team: 'app', reason: 'the team node did not answer' }] }
    await showProjects({ projectProgress: true }, () => json(unread))
    const row = within(within(await bars()).getByRole('listitem'))
    expect(row.getByText('Its team’s progress could not be read.')).toBeInTheDocument()
    expect(row.queryByText('0')).not.toBeInTheDocument()
    expect(row.queryByRole('button', { name: 'No progress for 3 hours' })).not.toBeInTheDocument()
  })

  it('says when a team of the unit did more than the node reads at once', async () => {
    const cut = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [], cut: ['app'] }
    await showProjects({ projectProgress: true }, () => json(cut))
    expect(within(await bars()).getByText(/the oldest hours show less than happened/)).toBeInTheDocument()
  })

  it('says nothing of a cut team that is not of the unit', async () => {
    const cut = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [], cut: ['site'] }
    await showProjects({ projectProgress: true }, () => json(cut))
    expect(within(await bars()).queryByText(/the oldest hours show less than happened/)).not.toBeInTheDocument()
  })

  it('shows the failure and a reload in place of the rows when the read fails, and the bars once it works', async () => {
    const user = userEvent.setup()
    let fails = true
    await showProjects({ projectProgress: true }, () => (fails ? json({ error: 'The node is down.' }, 503) : json({ org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] })))
    expect(await screen.findByRole('alert')).toHaveTextContent('The progress could not be read.')
    fails = false
    const before = asked.length
    await user.click(screen.getByRole('button', { name: 'Read the progress again' }))
    expect(await bars()).toBeInTheDocument()
    expect(asked.slice(before)).toEqual(['/api/orgs/acme/progress/projects'])
  })

  it('shows the rows with their names and barred counts while the node is asked', async () => {
    await showProjects({ projectProgress: true }, () => new Promise<Response>(() => undefined))
    const rows = await screen.findByRole('list', { name: 'Progress of each project in the last 24 hours' })
    expect(rows.closest('[aria-busy="true"]')).not.toBeNull()
    expect(within(rows).getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(within(rows).queryByText('6')).not.toBeInTheDocument()
  })

  it.each([
    ['a node that does not count it', {}],
    ['a node that refuses it', { projectProgress: true, projectProgressFailsWith: 403 }],
  ])('leaves the project list as it is without it on %s', async (_what, options) => {
    await showProjects(options)
    expect(await screen.findByRole('group', { name: 'Project' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Progress of each project in the last 24 hours' })).not.toBeInTheDocument()
  })

  it('speaks Japanese with プロジェクト and 進み', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true }, undefined, 'ja')
    const region = await screen.findByRole('region', { name: 'プロジェクトごとの、この 24 時間の進み' })
    expect(within(region).getByText('1 プロジェクト')).toBeInTheDocument()
    expect(within(region).getByText('20分前')).toBeInTheDocument()
    await user.click(within(region).getByRole('button', { name: '1 時間以内、進み 2 件' }))
    expect(within(region).getByRole('status')).toHaveTextContent('1 時間以内、進み 2 件、1 プロジェクト')
  })
})
