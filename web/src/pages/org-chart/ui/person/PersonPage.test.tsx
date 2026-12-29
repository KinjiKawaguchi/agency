import sampleTickets from '../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { en } from '@/i18n/en'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const isView = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/teams/app/view'

/** The node, with `agentParties` put in the answer of the app team's view as the home node would give it. */
function nodeWith(parties: readonly object[], activityFailsWith?: number) {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true, ...(activityFailsWith === undefined ? {} : { activityFailsWith }) })
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (!isView(request)) return answer
    return new Response(JSON.stringify({ ...(await answer.json()), agentParties: parties }), { status: answer.status, headers: { 'content-type': 'application/json' } })
  })
  return { node, client }
}
const open = (path: string, locale: 'en' | 'ja' = 'en', activityFailsWith?: number) =>
  renderApp({ path, locale, ...nodeWith([{ name: 'lead', id: 'app-lead' }], activityFailsWith), enrolled: true })

describe('the page of a person or an agent', () => {
  it('opens from the name in the tree, with the member’s name, kind and the state their team gives', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/app')
    await user.click(await within(await screen.findByRole('group', { name: 'Tree of units' })).findByRole('button', { name: 'App lead' }))
    await waitFor(() => expect(history.location.search).toContain('person=app-lead'))
    expect(await screen.findByRole('heading', { level: 2, name: /App lead/ })).toBeInTheDocument()
    const head = document.querySelector('.unit-head') as HTMLElement
    await waitFor(() => expect(head.textContent).toMatch(/Agent · Working/))
  })

  it('has its parts in one order, each with its icon: what they do now, their tasks, where they are, and what they may do', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    renderApp({ path: '/org/acme/app?person=app-lead', node, client: createApiClient(node.handle), enrolled: true })
    const titles = (): string[] => screen.getAllByRole('heading', { level: 3 }).map((title) => title.textContent ?? '')
    await waitFor(() => expect(titles()).toEqual(['What they are doing now', 'Tasks they hold', 'Where they are', 'Permissions']))
    for (const title of titles()) expect(screen.getByRole('region', { name: title }).querySelector('.part-head > .icon'), title).not.toBeNull()
  })

  it('goes back to the unit it was opened from', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/app?person=app-lead')
    const heading = await screen.findByRole('heading', { level: 2, name: /App lead/ })
    const header = heading.closest('header') as HTMLElement
    await user.click(within(header).getByRole('link', { name: 'App' }))
    await waitFor(() => expect(history.location.search).not.toContain('person='))
    expect(history.location.pathname).toBe('/org/acme/app')
    expect(await screen.findByRole('heading', { level: 2, name: 'App' })).toBeInTheDocument()
  })

  it('tells the recent activity of the agent by its runtime name, newest first, and none of another’s', async () => {
    open('/org/acme/app?person=app-lead')
    await screen.findByText('Recent activity')
    await waitFor(() => expect(document.querySelectorAll('.person-now .person-event').length).toBeGreaterThan(0))
    const rows = [...document.querySelectorAll('.person-now .person-event')]
    expect(rows.length).toBeLessThanOrEqual(8)
    const times = rows.map((row) => row.querySelector('time')?.getAttribute('datetime') ?? '')
    expect([...times].sort().reverse()).toEqual(times)
    expect(rows.every((row) => /lead/.test(row.textContent ?? '') || /A-|[A-Z]+-\d+/.test(row.textContent ?? ''))).toBe(true)
  })

  it('says where the member is, with the head marked, and links to the unit', async () => {
    open('/org/acme/app?person=app-lead')
    const where = await screen.findByText('Where they are')
    const section = where.closest('section') as HTMLElement
    expect(await within(section).findByRole('link', { name: 'App' })).toHaveAttribute('href', expect.stringContaining('/org/acme/app'))
    expect(section.textContent).toContain('Head')
  })

  it('says a state it cannot read for an agent the node gives no participant for, and a person’s state is shown only when the runtime gives it', async () => {
    open('/org/acme/dev?person=dev-lead')
    expect(await screen.findByText('The team does not report its state.')).toBeInTheDocument()
    open('/org/acme/product?person=alice')
    expect(await screen.findByText('A member’s state is shown only when the team’s runtime gives it.')).toBeInTheDocument()
  })

  describe('the tasks an agent holds', () => {
    // The node's own sample answer, with the tasks of the unit given to the agent whom the team's view names `lead`: in progress and done in a project, next and one more in the backlog outside.
    const held = {
      ...sampleTickets,
      teams: sampleTickets.teams.map((team) => ({
        ...team,
        epics: team.epics.map((epic) => ({ ...epic, children: epic.children.map((child) => ({ ...child, assignee: 'lead' })) })),
        withoutEpic: team.withoutEpic.map((one) => ({ ...one, assignee: 'lead' })),
      })),
    }
    const openWith = (ticketsAnswer: () => Response, options: { tickets?: boolean } = { tickets: true }, locale: 'en' | 'ja' = 'en', moves: readonly object[] = []) => {
      const node = createTestNode({ chart: 'sample', activity: true, conversations: true, ...options })
      const client = createApiClient(async (request) => {
        if (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/tickets') return ticketsAnswer()
        const answer = await node.handle(request)
        if (moves.length > 0 && new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/teams/app/activity') {
          const feed = await answer.json()
          return new Response(JSON.stringify({ ...feed, events: [...feed.events, ...moves] }), { status: answer.status, headers: { 'content-type': 'application/json' } })
        }
        if (!isView(request)) return answer
        return new Response(JSON.stringify({ ...(await answer.json()), agentParties: [{ name: 'lead', id: 'app-lead' }] }), { status: answer.status, headers: { 'content-type': 'application/json' } })
      })
      return renderApp({ path: '/org/acme/app?person=app-lead', locale, node, client, enrolled: true })
    }
    const ok = (body: unknown) => () => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })

    it('lists them by project with their state, the number held beside the heading and the backlog counted', async () => {
      openWith(ok(held))
      // The held tasks' code is loaded when the page needs it, which takes longer than a default wait in a full run.
      // The bar that stands in while the code loads is the same region, so the section is taken once what it holds is drawn.
      await screen.findByText('Sign in with a passkey', undefined, { timeout: 5000 })
      const section = screen.getByRole('region', { name: 'Tasks they hold' })
      expect(within(section).getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
      expect(within(section).getByText('Fix the date on the invoice page')).toBeInTheDocument()
      // The one done and the two in the backlog are not listed; the backlog is counted.
      expect(within(section).queryByText('Store the passkey’s public key')).not.toBeInTheDocument()
      expect(section.querySelector('.count')?.textContent?.trim()).toBe('2')
      const backlog = within(section).getByRole('link', { name: 'See 2 tasks in the backlog of App' })
      // The tasks tab of the team narrows to the name the team gives the agent, by the address.
      expect(backlog.getAttribute('href')).toContain('tab=tasks')
      expect(backlog.getAttribute('href')).toContain('assignee=lead')
      // The link says what it is for, in no sentence of its own: nothing else is in its line.
      expect(backlog.parentElement?.textContent).toBe('See 2 tasks in the backlog of App')
    })

    it('opens a task from its line on the tasks tab of its team, and the way back, named for them, returns to their page', async () => {
      const user = userEvent.setup()
      const { history } = openWith(ok(held))
      // The region is first the bar that stands in while the held tasks load, and a different element once they are drawn: ask the page again, not the bar.
      const line = await screen.findByRole('link', { name: 'Ask for a passkey on the sign-in page' }, { timeout: 5000 })
      expect(line.getAttribute('href')).toContain('tab=tasks')
      expect(line.getAttribute('href')).toContain('heldBy=app-lead')
      expect(line.getAttribute('href')).toContain('via=app')
      await user.click(line)
      await waitFor(() => expect(history.location.search).toContain('task='))
      const detail = await screen.findByRole('button', { name: '‹ App lead' })
      await user.click(detail)
      await waitFor(() => expect(history.location.search).toContain('person=app-lead'))
      expect(history.location.search).not.toContain('task=')
      expect(await screen.findByRole('region', { name: 'Tasks they hold' }, { timeout: 5000 })).toBeInTheDocument()
    })

    it('puts the moves of the tasks they hold in their recent activity, and the moves of no one else’s task', async () => {
      const at = new Date(Date.now() - 60_000).toISOString()
      openWith(ok(held), { tickets: true }, 'en', [
        { id: 'move-held', at, kind: 'statusChanged', ref: 'app#13', title: 'Ask for a passkey on the sign-in page', from: 'next', to: 'inProgress' },
        { id: 'move-other', at, kind: 'statusChanged', ref: 'app#999', title: 'A task of someone else', from: 'next', to: 'inProgress' },
      ])
      const now = await screen.findByRole('region', { name: 'What they are doing now' })
      await waitFor(() => expect(within(now).getByText(/Ask for a passkey on the sign-in page/)).toBeInTheDocument(), { timeout: 5000 })
      expect(within(now).queryByText(/A task of someone else/)).not.toBeInTheDocument()
    })

    it('says what the link of the backlog is for, in Japanese too, with no sentence around it', async () => {
      openWith(ok(held), { tickets: true }, 'ja')
      await screen.findByText('プロジェクトなし', undefined, { timeout: 5000 })
      const section = screen.getByRole('region', { name: '抱えているタスク' })
      const backlog = within(section).getByRole('link', { name: 'App のバックログで 2 件を見る' })
      expect(backlog.parentElement?.textContent).toBe('App のバックログで 2 件を見る')
    })

    it('counts the backlog from the node’s tasks of the agent in that team, not from what the page lists (#1888)', async () => {
      // One more task of the agent in the backlog: 3 there, while the page still lists 2.
      const more = (team: (typeof held.teams)[number]) =>
        team.withoutEpic.filter((one) => one.status === 'backlog').map((one) => ({ ...one, ref: 'app#22', prioritizeWith: 'app#22', title: 'Rename the export endpoint' }))
      openWith(ok({ ...held, teams: held.teams.map((team) => ({ ...team, withoutEpic: [...team.withoutEpic, ...more(team)] })) }))
      await screen.findByText('Sign in with a passkey', undefined, { timeout: 5000 })
      const section = screen.getByRole('region', { name: 'Tasks they hold' })
      expect(section.querySelector('.count')?.textContent?.trim()).toBe('2')
      expect(within(section).getByRole('link', { name: 'See 3 tasks in the backlog of App' })).toBeInTheDocument()
    })

    it('says task, not tasks, of one in the backlog', async () => {
      // The one free task in the backlog is left out: one is left there, the one in the epic.
      openWith(ok({ ...held, teams: held.teams.map((team) => ({ ...team, withoutEpic: team.withoutEpic.filter((one) => one.status !== 'backlog') })) }))
      await screen.findByText('Sign in with a passkey', undefined, { timeout: 5000 })
      const section = screen.getByRole('region', { name: 'Tasks they hold' })
      expect(within(section).getByRole('link', { name: 'See 1 task in the backlog of App' })).toBeInTheDocument()
      expect(within(section).queryByRole('link', { name: /1 tasks/ })).not.toBeInTheDocument()
    })

    it('says it in Japanese with the owner’s words', async () => {
      const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
      const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/tickets' ? ok({ ...held, teams: [{ ...held.teams[0], epics: [], withoutEpic: [] }] })() : node.handle(request)))
      renderApp({ path: '/org/acme/app?person=app-lead', locale: 'ja', node, client, enrolled: true })
      // The first region of that name may be the stand-in for code still loading, which another element takes the place of.
      await waitFor(() => expect(screen.getByRole('region', { name: '抱えているタスク' }).querySelector('[aria-busy="true"]')).toBeNull())
      expect(screen.getByText('抱えているタスク')).toBeInTheDocument()
    })

    it('says in English that an agent holding none in progress, waiting for release or next holds nothing to list, while it is named by a team', async () => {
      // The node's own answer gives `lead` no task: the epic is the project's and the tasks are others'.
      openWith(ok(sampleTickets))
      expect(await screen.findByText('No tasks in progress, waiting for release or next.', undefined, { timeout: 5000 })).toBeInTheDocument()
      // With every team read, none held is said as 0 beside the heading.
      expect(screen.getByRole('region', { name: 'Tasks they hold' }).querySelector('.count')?.textContent?.trim()).toBe('0')
    })

    it('says it in Japanese with the states joined by 、, as the owner reads them', async () => {
      const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
      const client = createApiClient(async (request) => {
        if (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/tickets') return ok(sampleTickets)()
        const answer = await node.handle(request)
        if (!isView(request)) return answer
        return new Response(JSON.stringify({ ...(await answer.json()), agentParties: [{ name: 'lead', id: 'app-lead' }] }), { status: answer.status, headers: { 'content-type': 'application/json' } })
      })
      renderApp({ path: '/org/acme/app?person=app-lead', locale: 'ja', node, client, enrolled: true })
      expect(await screen.findByText('作業中、リリース待ち、次にやるタスクは、ありません。', undefined, { timeout: 5000 })).toBeInTheDocument()
    })

    it('draws no section at all for a viewer the node gives no tickets to: not "no tasks"', async () => {
      openWith(ok(held), {})
      await screen.findByText('What they are doing now')
      await new Promise((resolve) => setTimeout(resolve, 300))
      expect(screen.queryByRole('region', { name: 'Tasks they hold' })).not.toBeInTheDocument()
      expect(screen.queryByText('No tasks in progress, waiting for release or next.')).not.toBeInTheDocument()
    })

    it('says the tasks of an agent no team names cannot be found, and not that it holds none', async () => {
      const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
      renderApp({ path: '/org/acme/dev?person=dev-lead', node, client: createApiClient(node.handle), enrolled: true })
      expect(await screen.findByText('Their tasks cannot be found, because no team names them.', undefined, { timeout: 5000 })).toBeInTheDocument()
      expect(screen.queryByText('No tasks in progress, waiting for release or next.')).not.toBeInTheDocument()
    })

    it('says it could not read them when the tickets fail, with the way to try again', async () => {
      openWith(() => new Response(JSON.stringify({ error: 'The node is unavailable.' }), { status: 503, headers: { 'content-type': 'application/json' } }))
      const section = await waitFor(() => within(screen.getByRole('region', { name: 'Tasks they hold' })).getByRole('alert').closest('section') as HTMLElement, { timeout: 5000 })
      expect(within(section).getByRole('button', { name: 'Try again' })).toBeInTheDocument()
    })
  })

  it('says on the viewer’s own page how many requests wait for their answer, in which teams, with the way to the inbox, and not on another person’s page', async () => {
    open('/org/acme/studio?person=bob')
    const now = (await screen.findByText('Requests for you')).closest('section') as HTMLElement
    await waitFor(() => expect(now.textContent).toContain('3 requests are waiting for your answer (3 in App).'))
    expect(within(now).getByRole('link', { name: 'See them in the Inbox' })).toHaveAttribute('href', '/desk')
    expect(now.textContent).not.toContain('A member’s state is shown only')
    // What they are doing is a section of its own, as on every member's page, so the owner's page has both.
    expect(screen.getByRole('region', { name: 'What you are doing now' })).toBeInTheDocument()
  })

  it('says none waiting on the viewer’s own page when the teams have no request for them', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, nothingWaiting: true })
    renderApp({ path: '/org/acme/studio?person=bob', node, client: createApiClient(node.handle), enrolled: true })
    expect(await screen.findByText('No requests are waiting for your answer.')).toBeInTheDocument()
  })

  it('reads as a count in each team, never as a team named after its number', () => {
    const waiting = en.unitPerson.now.waiting
    expect(waiting.some(4, [waiting.team('App', 3), waiting.team('Web', 1)])).toBe('4 requests are waiting for your answer (3 in App, 1 in Web).')
    expect(waiting.some(1, [waiting.team('App', 1)])).toBe('1 request is waiting for your answer (1 in App).')
  })

  it('says it in Japanese on the viewer’s own page', async () => {
    open('/org/acme/studio?person=bob', 'ja')
    const now = (await screen.findByText('あなた宛てのリクエスト')).closest('section') as HTMLElement
    await waitFor(() => expect(now.textContent).toMatch(/あなたの返事を待っているリクエストが \d+ 件あります（.+ \d+ 件）。/))
    expect(within(now).getByRole('link', { name: 'インボックスで見る' })).toBeInTheDocument()
  })

  it('names the team of the org that cannot be read, and never says none for it', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => (isView(request) ? new Response(JSON.stringify({ error: 'down' }), { status: 500, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org/acme/studio?person=bob', node, client, enrolled: true })
    expect(await screen.findByText('App cannot be read yet, so what waits there is not known.', undefined, { timeout: 10000 })).toBeInTheDocument()
    expect(screen.queryByText('No requests are waiting for your answer.')).not.toBeInTheDocument()
  }, 15000)

  it('says nothing of a count while a team’s view has not answered: a loading bar, never the sentence for none', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => (isView(request) ? new Promise<Response>(() => {}) : node.handle(request)))
    renderApp({ path: '/org/acme/studio?person=bob', node, client, enrolled: true })
    const now = (await screen.findByText('Requests for you')).closest('section') as HTMLElement
    await waitFor(() => expect(now.querySelector('[aria-busy="true"]')).not.toBeNull())
    expect(now.textContent).not.toContain('No requests are waiting')
    expect(now.textContent).not.toContain('waiting for your answer')
  })

  it('keeps this org’s count when a team of another org cannot be read', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, moreOrgs: true })
    renderApp({ path: '/org/acme/studio?person=bob', node, client: createApiClient(node.handle), enrolled: true })
    const now = (await screen.findByText('Requests for you')).closest('section') as HTMLElement
    await waitFor(() => expect(now.textContent).toContain('3 requests are waiting for your answer (3 in App).'), { timeout: 10000 })
    expect(now.textContent).not.toContain('cannot be read')
  }, 15000)

  it('says there is no such member for a name the org does not have', async () => {
    open('/org/acme/app?person=nobody')
    expect(await screen.findByText('No such participant')).toBeInTheDocument()
  })

  it('says it in Japanese, with the owner’s words', async () => {
    open('/org/acme/app?person=app-lead', 'ja')
    expect(await screen.findByText('いまやっていること')).toBeInTheDocument()
    expect(screen.getByText('最近の動き')).toBeInTheDocument()
    expect(screen.getByText('所属')).toBeInTheDocument()
    expect(within(document.querySelector('.person-body') as HTMLElement).getByText('ライブ')).toBeInTheDocument()
  })

  it.each([503, 403])('says what they did lately is not known when the teams answer %s for their activity, never that nothing happened and never that no team reports it', async (status) => {
    open('/org/acme/app?person=app-lead', 'en', status)
    expect(await screen.findByText(/^App(, App for iPhone)? could not be read, so what they did lately is not known\.$/)).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
    expect(screen.queryByText('No team under their unit reports activity.')).not.toBeInTheDocument()
  })

  it('does not say that nothing happened, nor that the teams could not be read, when every team answers 404: they report no activity', async () => {
    open('/org/acme/app?person=app-lead', 'en', 404)
    await screen.findByText('Recent activity')
    await waitFor(() => expect(document.querySelector('.person-now [aria-busy="true"]')).toBeNull())
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
    expect(screen.queryByText(/could not be read, so what they did lately/)).not.toBeInTheDocument()
  })

  it('says it in Japanese, with the team’s name, when the activity of the team cannot be read', async () => {
    open('/org/acme/app?person=app-lead', 'ja', 503)
    expect(await screen.findByText(/^App(、App for iPhone)? を読めませんでした。最近の動きは分かりません。$/)).toBeInTheDocument()
    expect(screen.queryByText('所属するチームの下に、動きを知らせるエージェントのチームがありません。')).not.toBeInTheDocument()
  })

  it('draws a bar for the feed while it is read, and neither "nothing happened" nor "cannot be read" before the answer', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/activity') ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
    await screen.findByText('Recent activity')
    expect(document.querySelector('.person-now [aria-busy="true"] .skeleton')).not.toBeNull()
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
    expect(screen.queryByText(/cannot be read yet/)).not.toBeInTheDocument()
  })

  it('draws a bar for the state in the head while the teams are read, and not "does not report its state"', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient((request) => (/\/teams\/[^/]+\/view$/.test(new URL(request.url, 'http://mock.local').pathname) ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
    await screen.findByRole('heading', { level: 2, name: /App lead/ })
    await waitFor(() => expect(document.querySelector('.unit-head .skeleton')).not.toBeNull())
    expect(screen.queryByText('The team does not report its state.')).not.toBeInTheDocument()
  })

  it('does not say the tasks of an agent cannot be found while the teams that name it are read: a bar, with the heading’s words', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    const client = createApiClient((request) => (/\/teams\/[^/]+\/view$/.test(new URL(request.url, 'http://mock.local').pathname) ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
    await screen.findByRole('region', { name: 'Tasks they hold' })
    await waitFor(() => expect(screen.getByRole('region', { name: 'Tasks they hold' }).querySelector('.skeleton')).not.toBeNull())
    expect(screen.queryByText('Their tasks cannot be found, because no team names them.')).not.toBeInTheDocument()
  })

  it('has no recent activity and no live mark for a person, who has no events by a runtime name', async () => {
    open('/org/acme/product?person=alice')
    await screen.findByText('A member’s state is shown only when the team’s runtime gives it.')
    expect(screen.queryByText('Recent activity')).not.toBeInTheDocument()
    expect(within(document.querySelector('.person-body') as HTMLElement).queryByText('Live')).not.toBeInTheDocument()
  })

  it('says no team reports activity for an agent whose unit has no team under it, and not that nothing has happened', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/orgs/acme/chart') return answer
      const chart = (await answer.json()) as { members: Array<{ id: string; kind: string; unit?: string }> }
      const members = chart.members.map((one) => (one.id === 'carol' ? { ...one, kind: 'agent', unit: 'studio' } : one))
      return new Response(JSON.stringify({ ...chart, members }), { status: answer.status, headers: answer.headers })
    })
    renderApp({ path: '/org/acme/studio?person=carol', node, client, enrolled: true })
    expect(await screen.findByText('No team under their unit reports activity.')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
  })

  it('names the unit a member sits in as their main one and the others they head as also', async () => {
    open('/org/acme/dev?person=dev-lead')
    const section = (await screen.findByText('Where they are')).closest('section') as HTMLElement
    // Their own line stands right under the level it is in.
    const postUnder = async (name: string): Promise<string> => (await within(section).findByRole('link', { name })).closest('li')?.nextElementSibling?.textContent ?? ''
    expect(await postUnder('Development')).toContain('Main')
    expect(await postUnder('Development')).not.toContain('Also')
    expect(await postUnder('Web')).toContain('Also')
    expect(await postUnder('Web')).not.toContain('Main')
  })

  /** The bar over the page, once the member it is of stands on it. */
  const bar = async (name: RegExp): Promise<HTMLElement> => {
    await screen.findByRole('heading', { level: 2, name })
    return document.querySelector('.unit-head') as HTMLElement
  }

  it('marks a head in the bar, and names the other unit they head', async () => {
    open('/org/acme/dev?person=dev-lead')
    const head = await bar(/Development lead/)
    expect(within(head).getByText('Head')).toBeInTheDocument()
    expect(within(head).getByText('Also heads Web')).toBeInTheDocument()
  })

  it('says how many more units they head where there are several', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/orgs/acme/chart') return answer
      const chart = (await answer.json()) as { members: Array<{ id: string; heads: string[] }> }
      const members = chart.members.map((one) => (one.id === 'dev-lead' ? { ...one, heads: ['dev', 'web', 'app'] } : one))
      return new Response(JSON.stringify({ ...chart, members }), { status: answer.status, headers: answer.headers })
    })
    renderApp({ path: '/org/acme/dev?person=dev-lead', node, client, enrolled: true })
    expect(within(await bar(/Development lead/)).getByText('Also heads 2 more')).toBeInTheDocument()
  })

  it('marks the head of the whole org, who sits in no unit', async () => {
    open('/org/acme/product?person=alice')
    expect(within(await bar(/Alice/)).getByText('Head')).toBeInTheDocument()
  })

  it('has no head mark for one who heads nothing', async () => {
    open('/org/acme/web?person=carol')
    expect(within(await bar(/Carol/)).queryByText('Head')).not.toBeInTheDocument()
  })
})
