import sample from '../../../testdata/client/tickets.json' with { type: 'json' }
import { act, cleanup, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const ticketsTab = () => screen.queryByRole('link', { name: 'Tasks' })
const section = async (name: string) => within(await screen.findByRole('region', { name }))
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isTickets = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/tickets')

/** A node that lists the capability and answers its tickets read with `answer`. */
function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ tickets: true })
  return { node, client: createApiClient(async (request) => (isTickets(request) ? answer(request) : node.handle(request))) }
}

describe('the owner’s screen of all the work', () => {
  it('draws every project with its sub-tasks and every task in no project, by the priority work is handed out in', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Tasks' })).toBeInTheDocument()
    const epics = await section('Projects')
    expect(epics.getByRole('heading', { level: 3, name: 'High' })).toBeInTheDocument()
    expect(epics.getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(epics.getByText('1 of 3 done')).toBeInTheDocument()
    expect(epics.getByText('Explain passkeys on the help page')).toBeInTheDocument()
    expect(epics.getAllByText('High, from its project')).toHaveLength(2)
    expect(epics.getByText('Team Site')).toBeInTheDocument()
    expect(epics.getByText('acme/app#41')).toBeInTheDocument()
    expect(epics.getByText('held by bob')).toBeInTheDocument()
    const loose = await section('Tasks in no project')
    const groups = loose.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)
    expect(groups).toEqual(['Deferred', 'No priority'])
    expect(loose.getAllByText('Not handed out', { exact: false })).toHaveLength(2)
  })

  it('names the teams whose tasks are not here, first, and never the node’s reason', async () => {
    const { node, client } = answering(() => json({ ...sample, unavailable: [{ team: 'site', reason: 'the team’s node did not answer' }] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('site could not be read')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
    expect(screen.getByText('These teams’ tasks are not here:')).toBeInTheDocument()
  })

  it('shows the failure of a read, not an empty screen and not a count', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('No team reports a task.')).not.toBeInTheDocument()
    expect(screen.queryByText(/of \d+ done/)).not.toBeInTheDocument()
  })

  it('says nothing is reported when no team has a task, and draws no count it was not given', async () => {
    const { node, client } = answering(() => json({ ...sample, teams: [] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('No team reports a task.')).toBeInTheDocument()
    expect(screen.queryByText(/of \d+ done/)).not.toBeInTheDocument()
  })

  it('shows the finished projects when they are all there is, counting them, and not that no team reports a task', async () => {
    const team = structuredClone(sample.teams[0]) as unknown as { epics: Array<Record<string, unknown>>; withoutEpic: unknown[] }
    const base = team.epics[0] as { children: Array<Record<string, unknown>> } & Record<string, unknown>
    const done = (ref: string, title: string) => ({ ...base, ref, title, status: 'done', children: base.children.map((child) => ({ ...child, status: 'done' })) })
    team.epics = [done('app#1', 'The first web client'), done('app#2', 'The second web client')]
    team.withoutEpic = []
    const { node, client } = answering(() => json({ ...sample, teams: [team] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    expect(await screen.findByText('Finished projects (2)')).toBeInTheDocument()
    expect(screen.queryByText('No team reports a task.')).not.toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Projects' })).toBeInTheDocument()
  })

  it('folds the finished projects after the priority groups and keeps a done project with an open child among them', async () => {
    const team = structuredClone(sample.teams[0]) as unknown as { epics: Array<Record<string, unknown>> }
    const base = team.epics[0] as { children: Array<Record<string, unknown>> } & Record<string, unknown>
    const finished = { ...base, ref: 'app#1', title: 'The first web client', status: 'done', children: base.children.map((child) => ({ ...child, status: 'done' })) }
    const stillOpen = { ...base, ref: 'app#2', title: 'Closed with a child open', status: 'done' }
    team.epics = [finished, stillOpen]
    const { node, client } = answering(() => json({ ...sample, teams: [team] }))
    renderApp({ path: '/tickets', node, client, enrolled: true })
    const fold = await screen.findByText('Finished projects (1)')
    const details = fold.closest('details') as HTMLDetailsElement
    expect(details.open).toBe(false)
    expect(within(details).getByText('The first web client')).not.toBeVisible()
    expect(screen.getAllByText('The first web client')).toHaveLength(1)
    const open = screen.getByText('Closed with a child open')
    expect(open.closest('details')).toBeNull()
    fold.click()
    await waitFor(() => expect(within(details).getByText('The first web client')).toBeVisible())
  })

  describe('an org with thousands of tasks in no project', () => {
    type Loose = Record<string, unknown>
    /** `count` made-up tickets in no epic with this status and priority (none when absent), refs `<prefix>#1` and on. */
    const made = (prefix: string, count: number, status: string, effectivePriority?: string): Loose[] =>
      Array.from({ length: count }, (_, index) => ({
        ref: `${prefix}#${index + 1}`,
        title: `${prefix} ${index + 1}`,
        status,
        team: 'App',
        pullRequests: [],
        ...(effectivePriority === undefined ? {} : { effectivePriority, priority: effectivePriority, prioritizeWith: `${prefix}#${index + 1}` }),
      }))
    const answeringWith = (withoutEpic: Loose[]) => {
      const team = { ...structuredClone(sample.teams[0]), epics: [], withoutEpic }
      return answering(() => json({ ...sample, teams: [team] }))
    }
    const rows = (within_: HTMLElement) => within_.querySelectorAll('li.tk-ticket').length

    it('draws the open ones as they are and folds the thousands done, counting them, and draws them only when asked', async () => {
      const open = [...made('b', 5, 'backlog'), ...made('n', 6, 'next'), ...made('p', 7, 'inProgress'), ...made('r', 3, 'release')]
      const { node, client } = answeringWith([...made('d', 2_424, 'done'), ...open])
      renderApp({ path: '/tickets', node, client, enrolled: true })
      const loose = await screen.findByRole('region', { name: 'Tasks in no project' })
      const fold = await within(loose).findByText('Done (2,424)')
      expect(rows(loose)).toBe(21)
      expect(within(loose).getByText('b 1')).toBeVisible()
      expect(within(loose).queryByText('d 1')).not.toBeInTheDocument()
      const details = fold.closest('details') as HTMLDetailsElement
      expect(details.open).toBe(false)
      act(() => fold.click())
      await waitFor(() => expect(rows(loose)).toBe(21 + 2_424))
      // Open means open on the screen too, not only rows in the page.
      expect(details.open).toBe(true)
      expect(within(details).getByText('d 2424')).toBeVisible()
      act(() => fold.click())
      await waitFor(() => expect(rows(loose)).toBe(21))
      expect(details.open).toBe(false)
      expect(within(loose).queryByText('d 2424')).not.toBeInTheDocument()
    })

    it('draws 100 open tasks of a group as they are and folds 101 under their count', async () => {
      const { node, client } = answeringWith([...made('a', 100, 'next', 'high'), ...made('c', 101, 'next', 'low')])
      renderApp({ path: '/tickets', node, client, enrolled: true })
      const loose = await screen.findByRole('region', { name: 'Tasks in no project' })
      const fold = await within(loose).findByText('Open (101)')
      expect(within(loose).queryByText('Open (100)')).not.toBeInTheDocument()
      expect(rows(loose)).toBe(100)
      expect(within(loose).getByText('a 100')).toBeVisible()
      expect(within(loose).queryByText('c 1')).not.toBeInTheDocument()
      act(() => fold.click())
      await waitFor(() => expect(rows(loose)).toBe(201))
    })

    it('counts a status it does not know as open, and shows a group that has only done tasks with its fold', async () => {
      const { node, client } = answeringWith([...made('u', 2, 'a status from a later release', 'high'), ...made('d', 3, 'done', 'low')])
      renderApp({ path: '/tickets', node, client, enrolled: true })
      const loose = await screen.findByRole('region', { name: 'Tasks in no project' })
      expect(await within(loose).findByText('u 1')).toBeVisible()
      expect(within(loose).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual(['High', 'Low'])
      expect(within(loose).getByText('Done (3)')).toBeInTheDocument()
      // No fold for the group with nothing done, and no empty list for the group with nothing open.
      expect(within(loose).getAllByText(/^Done/)).toHaveLength(1)
      expect(loose.querySelectorAll('ul.tk-children')).toHaveLength(1)
      expect(rows(loose)).toBe(2)
    })

    it('follows a read again: a task that was open and is done now moves into the fold, and a group of 100 open is drawn as it is', async () => {
      let withoutEpic = [...made('o', 101, 'next'), ...made('d', 1, 'done')]
      const team = () => ({ ...structuredClone(sample.teams[0]), epics: [], withoutEpic })
      const { node, client } = answering(() => json({ ...sample, teams: [team()] }))
      renderApp({ path: '/tickets', node, client, enrolled: true })
      const loose = await screen.findByRole('region', { name: 'Tasks in no project' })
      expect(await within(loose).findByText('Open (101)')).toBeInTheDocument()
      expect(within(loose).getByText('Done (1)')).toBeInTheDocument()
      expect(rows(loose)).toBe(0)
      withoutEpic = [...made('o', 101, 'next').map((one) => (one.ref === 'o#1' ? { ...one, status: 'done' } : one)), ...made('d', 1, 'done')]
      await refreshQueries(['tickets'])
      expect(await within(loose).findByText('Done (2)')).toBeInTheDocument()
      expect(within(loose).queryByText(/^Open/)).not.toBeInTheDocument()
      expect(rows(loose)).toBe(100)
      expect(within(loose).queryByText('o 1')).not.toBeInTheDocument()
    })

    it('says it in Japanese, with the thousands separated', async () => {
      const { node, client } = answeringWith([...made('d', 2_424, 'done'), ...made('o', 101, 'next')])
      renderApp({ path: '/tickets', node, client, enrolled: true, locale: 'ja' })
      const loose = await screen.findByRole('region', { name: 'プロジェクトに属さないタスク' })
      expect(await within(loose).findByText('完了(2,424)')).toBeInTheDocument()
      expect(within(loose).getByText('未完了(101)')).toBeInTheDocument()
    })
  })

  it('says in Japanese that a team could not be read, and never in the node’s words', async () => {
    const { node, client } = answering(() => json({ ...sample, unavailable: [{ team: 'site', reason: 'the team’s node did not answer' }] }))
    renderApp({ path: '/tickets', node, client, enrolled: true, locale: 'ja' })
    expect(await screen.findByText('site を読めませんでした')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
  })

  it('is in the menu, under the organization, for the owner', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    await section('Projects')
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
    expect(await screen.findByText('This node does not report tasks yet.')).toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/tickets'))).toBe(false)
    expect(ticketsTab()).not.toBeInTheDocument()
  })

  it('says an org whose tasks the viewer cannot read is not shown, and which one is, and says nothing for one that is or none asked for', async () => {
    renderApp({ path: '/tickets?org=nowhere', node: createTestNode({ tickets: true }), enrolled: true })
    expect(await screen.findByText('The org “nowhere” is not one whose tasks you can read. Showing Acme.')).toBeInTheDocument()
    await section('Projects')
    cleanup()
    renderApp({ path: '/tickets?org=acme', node: createTestNode({ tickets: true }), enrolled: true })
    await section('Projects')
    expect(screen.queryByText(/is not one whose tickets/)).not.toBeInTheDocument()
    cleanup()
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true })
    await section('Projects')
    expect(screen.queryByText(/is not one whose tickets/)).not.toBeInTheDocument()
  })

  it('says it in Japanese, and names what was asked for as the node would print it', async () => {
    renderApp({ path: '/tickets?org=no%E2%80%AEwhere', node: createTestNode({ tickets: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByText('組織「no?where」のタスクは読めません。Acme を表示しています。')).toBeInTheDocument()
  })

  it('is in Japanese with the glossary’s words', async () => {
    renderApp({ path: '/tickets', node: createTestNode({ tickets: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('heading', { level: 1, name: 'タスク' })).toBeInTheDocument()
    const epics = await section('プロジェクト')
    expect(epics.getByRole('heading', { level: 3, name: '高' })).toBeInTheDocument()
    expect(epics.getByText('3 件中 1 件完了')).toBeInTheDocument()
    expect(epics.getAllByText('高(プロジェクトから)')).toHaveLength(2)
  })
})
