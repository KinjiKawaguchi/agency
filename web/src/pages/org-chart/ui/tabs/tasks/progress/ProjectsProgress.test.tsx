import sample from '../../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { readTickets } from '@/api/ticketsAnswers'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from '../TabProviders'
import { TasksView } from '../TasksView'
import { loadTaskParts } from '../parts'

beforeAll(() => loadTaskParts())

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }
const answer = readTickets(sample)
const NOW = new Date('2026-11-24T12:00:00Z')
/** The paths the screen asked for, in order. */
const asked: string[] = []
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The projects of the tab on a node made with `options`; `progress` replaces the node's answer to the progress route when given. */
async function showProjects(options: Parameters<typeof createTestNode>[0], progress?: () => Response | Promise<Response>, locale: 'en' | 'ja' = 'en', tickets = answer) {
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
      <TasksView chart={chart} unit="top" answer={tickets} />
    </TabProviders>,
  )
  await userEvent.setup().click(screen.getByRole('button', { name: /^(Projects|プロジェクト)$/ }))
}

const BARS = 'Progress of each project in the last 24 hours'
const PASSKEY_HISTORY = 'Sign in with a passkey: progress over time'
async function bars() {
  await userEvent.setup().click(await screen.findByRole('button', { name: PASSKEY_HISTORY }))
  return screen.findByRole('region', { name: BARS })
}
const projectRow = (region: HTMLElement) => within(region.querySelector('.pp-rows > .pp-row') as HTMLElement)

afterEach(cleanup)

describe('the progress of each project on the tasks tab', () => {
  it('puts a completion ring beside the project name and opens progress history from it', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true, projectDoneWindows: true })
    const ring = await screen.findByRole('button', { name: PASSKEY_HISTORY })
    const heading = within(ring.parentElement!)
    expect(heading.getByRole('button', { name: /^Sign in with a passkey(?!:)/ })).toBeVisible()
    expect(within(ring).getByRole('img', { name: '1 of 3' })).toBeInTheDocument()
    expect(ring).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('region', { name: BARS })).not.toBeInTheDocument()
    await user.click(ring)
    expect(ring).toHaveAttribute('aria-expanded', 'true')
    expect(await screen.findByRole('region', { name: BARS })).toBeVisible()
    await user.click(ring)
    expect(screen.queryByRole('region', { name: BARS })).not.toBeInTheDocument()
  })

  it('names equal-count rings by project and shows the opened project first', async () => {
    const user = userEvent.setup()
    const team = sample.teams[0]!
    const first = team.epics[0]!
    const second = {
      ...first,
      ref: 'app#30',
      title: 'Recover access',
      children: first.children.map((task, index) => ({ ...task, ref: `app#${31 + index}`, parent: 'app#30' })),
    }
    await showProjects({ projectProgress: true }, undefined, 'en',
      readTickets({ ...sample, teams: [{ ...team, epics: [first, second] }] }))
    const one = await screen.findByRole('button', { name: PASSKEY_HISTORY })
    const two = screen.getByRole('button', { name: 'Recover access: progress over time' })
    for (const [ring, other, project, next] of [
      [two, one, 'Recover access', 'Sign in with a passkey'],
      [one, two, 'Sign in with a passkey', 'Recover access'],
    ] as const) {
      expect(ring).toHaveAccessibleDescription('1 of 3')
      await user.click(ring)
      const region = within(await screen.findByRole('region', { name: BARS }))
      const rows = region.getAllByRole('listitem')
      expect(within(rows[0]!).getByRole('button', { name: `Open ${project}` })).toBeVisible()
      expect(rows[0]).toHaveAttribute('aria-current', 'true')
      expect(within(rows[1]!).getByRole('button', { name: `Open ${next}` })).toBeVisible()
      expect(rows[1]).not.toHaveAttribute('aria-current')
      expect(other).toHaveAttribute('aria-expanded', 'false')
    }
  })

  it('draws each project as one bar of its tasks, the done ones filling it by the window they became done in, with its caption, its last move and its waiting pull requests', async () => {
    await showProjects({ projectProgress: true, projectDoneWindows: true })
    const region = await bars()
    expect(within(region).getByText('1 project')).toBeInTheDocument()
    const row = projectRow(region)
    expect(row.getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(row.getByText('app#10')).toBeInTheDocument()
    expect(row.getByText('1 of 3 done')).toBeInTheDocument()
    expect(row.getByText('20m ago')).toBeInTheDocument()
    expect(row.getByLabelText('Pull requests waiting: 1')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Ask for a passkey on the sign-in page/ })).toBeInTheDocument()
    const bar = row.getByRole('group', { name: 'Sign in with a passkey: 1 of 3 tasks done, 1 of them in the last 24 hours' })
    expect(within(bar).getAllByRole('button').map((part) => part.getAttribute('aria-label'))).toEqual(['3–5 hours ago: 1 task done'])
    expect(row.queryByRole('button', { name: 'No progress for 3 hours' })).not.toBeInTheDocument()
  })

  it('draws the done tasks as one part, no window’s colour, from a node that does not count them by window', async () => {
    await showProjects({ projectProgress: true })
    const bar = within(await bars()).getByRole('group', { name: 'Sign in with a passkey: 1 of 3 tasks done' })
    expect(bar.querySelector('.pp-unsplit')).not.toBeNull()
    expect(within(bar).queryByRole('button')).not.toBeInTheDocument()
  })

  it('picks a window by a touch on its part, says what it holds, and clears it by the round button or a second touch', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true, projectDoneWindows: true })
    const region = await bars()
    await user.click(within(region).getByRole('button', { name: '3–5 hours ago: 1 task done' }))
    expect(within(region).getByRole('status')).toHaveTextContent('3–5 hours ago: 1 task done in 1 project')
    expect(within(region).getByRole('button', { name: '3–5 hours ago: 1 task done' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(within(region).getByRole('button', { name: 'Clear selection' }))
    expect(within(region).getByText('1 project')).toBeInTheDocument()
    await user.click(within(region).getByRole('button', { name: '3–5 hours ago: 1 task done' }))
    await user.click(within(region).getByRole('button', { name: '3–5 hours ago: 1 task done' }))
    expect(within(region).queryByRole('status')).not.toBeInTheDocument()
  })

  it('opens a project from its row', async () => {
    const user = userEvent.setup()
    await showProjects({ projectProgress: true, projectDoneWindows: true })
    await user.click(within(await bars()).getByRole('button', { name: 'Open Sign in with a passkey' }))
    // It opens beside the list, whose progress history stays open.
    const beside = within(await screen.findByRole('region', { name: 'Sign in with a passkey' }))
    expect(beside.getByRole('button', { name: 'Close the project' })).toBeInTheDocument()
    const region = await beside.findByRole('region', { name: BARS })
    expect(region.querySelector('.pp-ramp')).toBeInTheDocument()
    expect(within(region).getByText('1 project')).toBeInTheDocument()
    expect(within(region).getByRole('group', { name: 'Sign in with a passkey: 1 of 3 tasks done, 1 of them in the last 24 hours' })).toBeInTheDocument()
    expect(within(region).getByRole('button', { name: '3–5 hours ago: 1 task done' })).toBeInTheDocument()
  })

  it('says a project that has not moved for the stall hours in amber, with a ring that picks the stalled projects', async () => {
    const user = userEvent.setup()
    const late = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [{ team: 'app', project: 'app#10', counts: [0, 0, 1, 0, 0], lastAt: '2026-11-24T08:00:00Z', doneIn24Hours: 0, doneCounts: [0, 0, 0, 0, 0] }], unavailable: [] }
    await showProjects({ projectProgress: true }, () => json(late))
    const region = await bars()
    expect(within(region).getByText('4h ago')).toHaveClass('pp-late')
    await user.click(within(region).getByRole('button', { name: 'No progress for 3 hours' }))
    expect(within(region).getByRole('status')).toHaveTextContent('1 project with no progress for 3 hours')
  })

  it('draws a project that did not move as its frame with the done tasks before the windows, and no last move in them', async () => {
    const still = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [] }
    await showProjects({ projectProgress: true }, () => json(still))
    const row = projectRow(await bars())
    expect(row.getByRole('group', { name: 'Sign in with a passkey: 1 of 3 tasks done, 0 of them in the last 24 hours' })).toBeInTheDocument()
    expect(row.getByRole('img', { name: 'Before the last 24 hours: 1 task done' })).toBeInTheDocument()
    expect(row.getByText('More than 24 hours ago')).toHaveClass('pp-late')
  })

  it('says a team whose progress was not read, and draws no count for it', async () => {
    const unread = { org: 'acme', generatedAt: NOW.toISOString(), windowHours: [1, 3, 5, 12, 24], projects: [], unavailable: [{ team: 'app', reason: 'the team node did not answer' }] }
    await showProjects({ projectProgress: true }, () => json(unread))
    const row = projectRow(await bars())
    expect(row.getByText('Its team’s progress could not be read.')).toBeInTheDocument()
    expect(row.queryByRole('group')).not.toBeInTheDocument()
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

  it('shows the rows with their names, and no bar, while the node is asked', async () => {
    await showProjects({ projectProgress: true }, () => new Promise<Response>(() => undefined))
    const rows = await screen.findByRole('list', { name: 'Progress of each project in the last 24 hours' })
    expect(rows.closest('[aria-busy="true"]')).not.toBeNull()
    expect(within(rows).getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(within(rows).queryByText('1 of 3 done')).not.toBeInTheDocument()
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
    await showProjects({ projectProgress: true, projectDoneWindows: true }, undefined, 'ja')
    await user.click(await screen.findByRole('button', { name: 'Sign in with a passkeyの進みの推移' }))
    const region = await screen.findByRole('region', { name: 'プロジェクトごとの、この 24 時間の進み' })
    expect(within(region).getByText('1 プロジェクト')).toBeInTheDocument()
    expect(within(region).getByText('20分前')).toBeInTheDocument()
    expect(within(region).getByText('完了 1 / 3')).toBeInTheDocument()
    await user.click(within(region).getByRole('button', { name: '3〜5 時間前、完了 1 件' }))
    expect(within(region).getByRole('status')).toHaveTextContent('3〜5 時間前、完了 1 件、1 プロジェクト')
  })
})
