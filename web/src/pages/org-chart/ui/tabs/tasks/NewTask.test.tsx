import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { buildEnvelope, newEnvelopeId, signEnvelope } from '@/device/envelope'
import { loadOutbox, saveOutbox } from '@/outbox/storage'
import { createTestNode, TEST_DEVICE, TEST_DEVICE_ID } from '@/test/testDevice'
import { createTicketAnswer } from './createTicket'
import { readTickets, type OrgTicketsAnswer } from '@/api/ticketsAnswers'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
const answer = readTickets(sample)
const oneTeam = chartOf(unit('top'), unit('app', 'top', true))
const section = (name: string) => screen.getByRole('region', { name })

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The tab starts on the tree; the rows that are looked for by their state are those of the list. */
const toList = (locale: 'en' | 'ja' = 'en') => {
  const list = screen.queryByRole('button', { name: locale === 'ja' ? '一覧' : 'List' })
  if (list !== null) fireEvent.click(list)
}

/** The tab’s view, on a node that gives `given` as the owner's tickets and takes the tasks asked for when `options` says so. */
function show(chart: OrgChart, unitId: string, given: OrgTicketsAnswer = answer, locale: 'en' | 'ja' = 'en', _events: readonly unknown[] = [], options: Parameters<typeof createTestNode>[0] = {}, holdDecisions = false, keepStorage = false, refuseWith: number | undefined = undefined, aboutIs: 'never' | 'fails' | undefined = undefined) {
  if (!keepStorage) window.localStorage.clear()
  const node = createTestNode({ moreOrgs: false, tickets: true, ...options })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/api/about' && aboutIs === 'never') return new Promise<Response>(() => undefined)
    if (path === '/api/about' && aboutIs === 'fails') return json({ error: 'The node is down.' }, 503)
    if (holdDecisions && path.endsWith('/envelopes')) return new Promise<Response>(() => undefined)
    if (refuseWith !== undefined && path.endsWith('/envelopes')) return json({ error: 'The node refuses it.' }, refuseWith)
    if (path === '/api/orgs/acme/tickets') return json(given === answer ? sample : given)
    return node.handle(request)
  })
  const rendered = render(
    <TabProviders client={client} locale={locale}>
      <TasksView chart={chart} unit={unitId} answer={given} />
    </TabProviders>,
  )
  toList(locale)
  return { node, ...rendered }
}

describe('a new task', () => {
  const open = async (user: ReturnType<typeof userEvent.setup>) => {
    await user.click(await screen.findByRole('button', { name: 'Add a task' }))
    return screen.findByRole('dialog', { name: 'New task' })
  }

  it('is asked for by a button, only where the node lists the capability and a team gave a place for it', async () => {
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    expect(await screen.findByRole('button', { name: 'Add a task' })).toBeInTheDocument()
  })

  it('is asked for only for the teams of the unit that is open: a unit with no team of its own, or beside the one that has a place, has none', async () => {
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('site', 'top', true), unit('idle', 'top'))
    for (const [unitId, offered] of [['top', true], ['app', true], ['site', false], ['idle', false]] as const) {
      show(chart, unitId, answer, 'en', [], { createTicket: true })
      if (offered) expect(await screen.findByRole('button', { name: 'Add a task' })).toBeInTheDocument()
      else {
        await new Promise((resolve) => setTimeout(resolve, 250))
        expect(screen.queryByRole('button', { name: 'Add a task' }), unitId).not.toBeInTheDocument()
      }
      cleanup()
    }
  })

  it('is not asked for on a node that does not list the capability', async () => {
    show(oneTeam, 'top')
    expect(await screen.findByRole('group', { name: 'Tasks or projects' })).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.queryByRole('button', { name: 'Add a task' })).not.toBeInTheDocument()
  })

  it.each(['never', 'fails'] as const)('is not asked for while the node has not said what it lists, nor when it cannot say (/api/about %s)', async (aboutIs) => {
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true }, false, false, undefined, aboutIs)
    expect(await screen.findByRole('group', { name: 'Tasks or projects' })).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 250))
    expect(screen.queryByRole('button', { name: 'Add a task' })).not.toBeInTheDocument()
  })

  it('is not asked for when no team of the unit gave a place', async () => {
    const team = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const { createWith: _own, ...without } = team
    show(oneTeam, 'top', { ...answer, teams: [{ ...without, epics: team.epics.map(({ createWith: _place, ...epic }) => epic) }] }, 'en', [], { createTicket: true })
    expect(await screen.findByRole('group', { name: 'Tasks or projects' })).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.queryByRole('button', { name: 'Add a task' })).not.toBeInTheDocument()
  })

  it('asks for a title, a project and a priority, and for a team only where the unit has more than one that can have one', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    expect(sheet.getByLabelText('Title')).toHaveFocus()
    expect(sheet.queryByLabelText('Team')).not.toBeInTheDocument()
    expect(within(sheet.getByLabelText('Project')).getAllByRole('option').map((one) => one.textContent)).toEqual(['No project', 'Sign in with a passkey'])
    expect(within(sheet.getByLabelText('Priority')).getAllByRole('option').map((one) => one.textContent)).toEqual(['None', 'Highest', 'High', 'Medium', 'Low', 'Deferred'])
  })

  it('does not send without a title, counts the characters it will send, and refuses a title that is too long or holds a line break', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    const make = sheet.getByRole('button', { name: 'Create' })
    expect(make).toBeDisabled()
    await user.type(sheet.getByLabelText('Title'), '  Fix it  ')
    expect(sheet.getByText('6 / 200')).toBeInTheDocument()
    expect(make).toBeEnabled()
    await user.clear(sheet.getByLabelText('Title'))
    await user.click(sheet.getByLabelText('Title'))
    await user.paste('x'.repeat(201))
    expect(sheet.getByText('The title is at most 200 characters.')).toBeInTheDocument()
    expect(make).toBeDisabled()
    await user.clear(sheet.getByLabelText('Title'))
    await user.paste('two\u202elines')
    expect(sheet.getByText('The title cannot hold a line break or a character that is not seen.')).toBeInTheDocument()
    expect(make).toBeDisabled()
  })

  it('does not send on Enter without a title', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    await user.click(sheet.getByLabelText('Title'))
    await user.keyboard('{Enter}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.envelopes()).toEqual([])
    expect(screen.getByRole('dialog')).toBeInTheDocument()
  })

  it('sends the title for the place of the team’s own tickets, with the priority, closes at once and keeps the ticket as a decision', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    await user.type(sheet.getByLabelText('Title'), '  Fix the sign-in link ')
    await user.selectOptions(sheet.getByLabelText('Priority'), 'high')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    // The sheet closes once this device has signed: after the click, not with it.
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'createTicket', org: 'acme', team: 'app', target: 'app', payload: { text: 'Fix the sign-in link', choice: 'high' } })
    expect(node.decisions()[0]).toMatchObject({ title: 'Fix the sign-in link', choice: 'high', choiceLabel: 'High' })
  })

  it('draws the ticket in the backlog at once with a reference of its own, not opened and not counted, until the node has taken it', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true }, true)
    const countBefore = screen.getByRole('button', { name: /^Tasks \d+$/ }).textContent
    const sheet = within(await open(user))
    await user.type(sheet.getByLabelText('Title'), 'Write the changelog')
    await user.selectOptions(sheet.getByLabelText('Priority'), 'low')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    const row = (await screen.findByText('Write the changelog')).closest('button') as HTMLElement
    expect(within(row).getByText(/^new-[0-9a-f]{6}$/)).toBeInTheDocument()
    expect(within(row).getByRole('img', { name: 'Priority Low' })).toBeInTheDocument()
    expect(row).toBeDisabled()
    expect(screen.getByRole('button', { name: /^Tasks \d+$/ }).textContent).toBe(countBefore)
    expect(within(section('Tasks that are backlog')).getByText('Write the changelog')).toBeInTheDocument()
  })

  const makeOne = async (user: ReturnType<typeof userEvent.setup>, title: string) => {
    const sheet = within(await open(user))
    await user.type(sheet.getByLabelText('Title'), title)
    await user.click(sheet.getByRole('button', { name: 'Create' }))
  }

  it('keeps the provisional row after the node has taken the decision, while the node has it queued for the team’s node and the answer does not hold the task', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true, outcome: 'queued' })
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(within(section('Tasks that are backlog')).getByText('Write the changelog')).toBeInTheDocument()
  })

  it('draws a decision once when the node has it queued in its log while this browser still waits for the envelope’s answer', async () => {
    const user = userEvent.setup()
    window.localStorage.clear()
    const node = createTestNode({ moreOrgs: false, tickets: true, createTicket: true, outcome: 'queued' })
    let isLogged = false
    const client = createApiClient(async (request) => {
      const path = new URL(request.url).pathname
      if (path === '/api/orgs/acme/tickets') return json(sample)
      if (path.endsWith('/envelopes')) {
        // The node has taken it (its log says so) and the answer does not reach this browser: the outbox keeps the entry.
        await node.handle(request)
        isLogged = true
        return new Promise<Response>(() => undefined)
      }
      return node.handle(request)
    })
    render(
      <TabProviders client={client}>
        <TasksView chart={oneTeam} unit="top" answer={answer} />
      </TabProviders>,
    )
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(isLogged).toBe(true))
    await waitFor(() => expect(loadOutbox().length).toBe(1))
    // The log is read again while the entry is still kept: both say the same decision.
    await new Promise((resolve) => setTimeout(resolve, 4000))
    expect(screen.getAllByText('Write the changelog')).toHaveLength(1)
  }, 20000)

  it('does not draw a queued decision of another kind as a new task', async () => {
    const user = userEvent.setup()
    window.localStorage.clear()
    const node = createTestNode({ moreOrgs: false, tickets: true, createTicket: true, outcome: 'queued' })
    const client = createApiClient(async (request) => {
      const path = new URL(request.url).pathname
      if (path === '/api/orgs/acme/tickets') return json(sample)
      if (path === '/api/decisions') {
        const body = (await (await node.handle(request)).json()) as { entries: Array<Record<string, unknown>> }
        return json({ ...body, entries: body.entries.map((entry) => ({ ...entry, kind: 'prioritize' })) })
      }
      return node.handle(request)
    })
    render(
      <TabProviders client={client}>
        <TasksView chart={oneTeam} unit="top" answer={answer} />
      </TabProviders>,
    )
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    await new Promise((resolve) => setTimeout(resolve, 1500))
    expect(screen.queryByText('Write the changelog')).not.toBeInTheDocument()
  }, 20000)

  it('does not draw a queued task of another org that the node’s log holds', async () => {
    const user = userEvent.setup()
    window.localStorage.clear()
    const node = createTestNode({ moreOrgs: false, tickets: true, createTicket: true, outcome: 'queued' })
    const client = createApiClient(async (request) => {
      const path = new URL(request.url).pathname
      if (path === '/api/orgs/acme/tickets') return json(sample)
      if (path === '/api/decisions') {
        const answered = await node.handle(request)
        const body = (await answered.json()) as { entries: Array<Record<string, unknown>> }
        return json({ ...body, entries: body.entries.map((entry) => ({ ...entry, org: 'elsewhere' })) })
      }
      return node.handle(request)
    })
    render(
      <TabProviders client={client}>
        <TasksView chart={oneTeam} unit="top" answer={answer} />
      </TabProviders>,
    )
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByText('Write the changelog')).not.toBeInTheDocument()
  })

  it('takes the provisional row away once the node has the decision no more queued: the tickets answer is the one that says what there is', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(screen.queryByText('Write the changelog')).not.toBeInTheDocument())
  })

  it.each([404, 403, 400])('does not draw a task the node refused (%i) in the list: the recent decisions say it, with the way to discard it', async (status) => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true }, false, false, status)
    await makeOne(user, 'Write the changelog')
    await waitFor(() => expect(loadOutbox().some((entry) => entry.phase === 'failed')).toBe(true))
    expect(screen.queryByText('Write the changelog')).not.toBeInTheDocument()
  })

  it('draws only the tickets asked for for the teams of this unit and its org', async () => {
    const make = async (org: string, team: string, title: string) => {
      const answerFor = createTicketAnswer({ org, team }, 'x', title, undefined, undefined)
      const envelope = await signEnvelope(TEST_DEVICE, TEST_DEVICE_ID, buildEnvelope({ answer: answerFor, account: 'alice', id: newEnvelopeId(), at: new Date() }))
      return { kind: 'ticket', id: envelope.body.id, org, team, itemKey: `ticket:${org}:${team}:${envelope.body.id}`, itemTitle: title, text: title, draft: { text: title, choice: null }, envelope, title, createdAt: new Date().toISOString(), attempts: 0, phase: 'retrying', nextAt: new Date(Date.now() + 3_600_000).toISOString() } as const
    }
    window.localStorage.clear()
    saveOutbox([await make('acme', 'app', 'Of this unit'), await make('other', 'app', 'Of another org'), await make('acme', 'site', 'Of another unit')])
    show(oneTeam, 'top', answer, 'en', [], { createTicket: true }, true, true)
    expect(await screen.findByText('Of this unit')).toBeInTheDocument()
    expect(screen.queryByText('Of another org')).not.toBeInTheDocument()
    expect(screen.queryByText('Of another unit')).not.toBeInTheDocument()
  })

  it('sends it for the project’s place when a project is chosen, and without a priority when none is', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    await user.type(sheet.getByLabelText('Title'), 'Write the changelog')
    await user.selectOptions(sheet.getByLabelText('Project'), 'Sign in with a passkey')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ target: 'app#10', payload: { text: 'Write the changelog' } })
    expect('choice' in (node.envelopes()[0]?.body.payload ?? {})).toBe(false)
  })

  it('draws a task asked for under a project that two teams of one node list in that project, by the place of the team it was asked for', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('mobile', 'top', true))
    const copy = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const mobile = { ...copy, team: 'mobile', createWith: 'mobile', withoutEpic: [], epics: copy.epics.map((epic) => ({ ...epic, createWith: 'mobile-under-10' })) }
    show(chart, 'top', { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], mobile] }, 'en', [], { createTicket: true }, true)
    const sheet = within(await open(user))
    await user.selectOptions(sheet.getByLabelText('Team'), 'mobile')
    await user.selectOptions(sheet.getByLabelText('Project'), 'Sign in with a passkey')
    await user.type(sheet.getByLabelText('Title'), 'Write the changelog')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    const row = (await within(section('Tasks that are backlog')).findByText('Write the changelog')).closest('.ut-row') as HTMLElement
    expect(within(row).getByText('Sign in with a passkey')).toBeInTheDocument()
  })

  it('offers only the teams of the unit that is open, though the answer has places of other teams of the org', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('site', 'top', true))
    const other = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const two = { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], { ...other, team: 'site', createWith: 'site', epics: [], withoutEpic: [] }] }
    show(chart, 'app', two, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    expect(sheet.queryByLabelText('Team')).not.toBeInTheDocument()
  })

  it('asks for the team first where the unit has two, and offers the projects of the team that is chosen', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('site', 'top', true))
    const other = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const two = { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], { ...other, team: 'site', createWith: 'site', epics: [], withoutEpic: [] }] }
    const { node } = show(chart, 'top', two, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    expect(within(sheet.getByLabelText('Team')).getAllByRole('option').map((one) => one.textContent)).toEqual(['Unit app', 'Unit site'])
    await user.selectOptions(sheet.getByLabelText('Team'), 'site')
    expect(within(sheet.getByLabelText('Project')).getAllByRole('option').map((one) => one.textContent)).toEqual(['No project'])
    await user.type(sheet.getByLabelText('Title'), 'A web task')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ team: 'site', target: 'site' })
  })

  it('goes back to the first place of a team when the team is changed after a project was chosen in another', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('site', 'top', true))
    const other = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const two = { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], { ...other, team: 'site', createWith: 'site', epics: [], withoutEpic: [] }] }
    const { node } = show(chart, 'top', two, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    await user.selectOptions(sheet.getByLabelText('Project'), 'Sign in with a passkey')
    await user.selectOptions(sheet.getByLabelText('Team'), 'site')
    await user.type(sheet.getByLabelText('Title'), 'A site task')
    await user.click(sheet.getByRole('button', { name: 'Create' }))
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body).toMatchObject({ team: 'site', target: 'site' })
  })

  it('is closed by Cancel and by Escape without sending anything, and gives the focus back to the button that opened it', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { createTicket: true })
    const sheet = within(await open(user))
    await user.type(sheet.getByLabelText('Title'), 'Never sent')
    await user.click(sheet.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Add a task' })).toHaveFocus()
    await open(user)
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(node.envelopes()).toEqual([])
  })

  it('says its words in Japanese', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'ja', [], { createTicket: true })
    await user.click(await screen.findByRole('button', { name: 'タスクを追加' }))
    const sheet = within(await screen.findByRole('dialog', { name: '新しいタスク' }))
    await user.click(sheet.getByLabelText('題'))
    await user.paste('あ'.repeat(201))
    expect(sheet.getByText('題は 200 字までです。')).toBeInTheDocument()
    expect(sheet.getByText('201 / 200')).toBeInTheDocument()
    expect(sheet.getByRole('button', { name: '作る' })).toBeDisabled()
    expect(sheet.getByRole('button', { name: 'やめる' })).toBeInTheDocument()
    expect(within(sheet.getByLabelText('プロジェクト')).getAllByRole('option').map((one) => one.textContent)).toEqual(['プロジェクトなし', 'Sign in with a passkey'])
  })
})
