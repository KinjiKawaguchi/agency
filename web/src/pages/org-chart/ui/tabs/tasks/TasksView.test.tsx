import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ActivityEvent } from '@/api/activityApi'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { readTickets, type OrgTicketsAnswer, type ShownTicket } from '@/api/ticketsAnswers'
import { PAGE } from './taskModel'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
const answer = readTickets(sample)

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The tab's view on a node that answers the team's activity with `events` (or fails to), and takes priorities when `options` says so. */
function show(chart: OrgChart, unitId: string, given: OrgTicketsAnswer = answer, locale: 'en' | 'ja' = 'en', events: readonly ActivityEvent[] | 'fails' = [], options: Parameters<typeof createTestNode>[0] = {}, node: { aboutIs?: 'never' | 'fails'; isCut?: boolean } = {}) {
  window.localStorage.clear()
  const test = createTestNode({ moreOrgs: false, ...options })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/api/about' && node.aboutIs === 'never') return new Promise<Response>(() => undefined)
    if (path === '/api/about' && node.aboutIs === 'fails') return json({ error: 'The node is down.' }, 503)
    if (path.endsWith('/activity')) return events === 'fails' ? json({ error: 'The activity could not be read.' }, 503) : json({ org: 'acme', team: 'app', generatedAt: new Date().toISOString(), truncated: node.isCut === true, events })
    return test.handle(request)
  })
  const view = (answerNow: OrgTicketsAnswer) => (
    <TabProviders client={client} locale={locale}>
      <TasksView chart={chart} unit={unitId} answer={answerNow} />
    </TabProviders>
  )
  const rendered = render(view(given))
  // The tab starts on the tree (TaskTree.test.tsx); the tests here are of the list, the board and the projects.
  const list = within(rendered.container).queryByRole('button', { name: locale === 'ja' ? '一覧' : 'List' })
  if (list !== null) fireEvent.click(list)
  return { node: test, ...rendered, again: (answerNow: OrgTicketsAnswer) => rendered.rerender(view(answerNow)) }
}

const oneTeam = chartOf(unit('top'), unit('app', 'top', true))
const rowsOf = (group: HTMLElement) => within(group).getAllByRole('button').filter((button) => button.classList.contains('ut-row'))
const section = (name: string) => screen.getByRole('region', { name })

const finishedAnswer = (): OrgTicketsAnswer => {
  const team = answer.teams[0]
  const epic = team?.epics[0]
  if (team === undefined || epic === undefined) throw new Error('the sample has an epic')
  const finished = { ...epic, ref: 'app#90', title: 'Finished project', children: [{ ...(epic.children[0] as ShownTicket), ref: 'app#91', status: 'done' as const }] }
  return { ...answer, teams: [{ ...team, epics: [epic, finished] }] }
}

describe('the projects of a unit', () => {
  it('leave out a project whose tasks are all done, in the count of the tab and in its list', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', finishedAnswer())
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    const names = screen.getAllByRole('button').filter((button) => button.classList.contains('ut-project') && !button.classList.contains('ut-project-head'))
    expect(names.map((one) => one.textContent)).toEqual([expect.stringContaining('Sign in with a passkey')])
    expect(screen.queryByText('Finished project')).not.toBeInTheDocument()
  })
})

describe('the tasks of a unit', () => {
  it('are in groups by state, in the order of the tab, with the count of each and the finished ones folded', () => {
    show(oneTeam, 'top')
    const heads = screen.getAllByRole('button', { expanded: undefined }).filter((button) => button.classList.contains('ut-group-head'))
    expect(heads.map((head) => head.textContent)).toEqual(['In progress, 1', 'Next, 1', 'Backlog, 2', 'Done, 1'])
    expect(heads[3]).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('Store the passkey\'s public key')).not.toBeInTheDocument()
  })

  it('draw a row with its priority, reference, state and title, the project, a pull request and who holds it, or that nobody does', () => {
    show(oneTeam, 'top')
    const working = rowsOf(section('Tasks that are in progress'))
    expect(working).toHaveLength(1)
    const row = within(working[0] as HTMLElement)
    expect(row.getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
    expect(row.getByText('app#13')).toBeInTheDocument()
    expect(row.getByRole('img', { name: 'In progress' })).toBeInTheDocument()
    expect(row.getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(row.getByText('Sign in with a passkey')).toBeInTheDocument()
    expect(row.getByText('PR 41')).toBeInTheDocument()
    expect(row.getByText('bob')).toBeInTheDocument()
    const next = within(rowsOf(section('Tasks that are next'))[0] as HTMLElement)
    expect(next.getByText('No assignee')).toBeInTheDocument()
    expect(next.getByRole('img', { name: 'Priority None' })).toBeInTheDocument()
    expect(next.queryByText(/^PR /)).not.toBeInTheDocument()
  })

  it('name the priority of a task by the word its icon draws', () => {
    show(oneTeam, 'top')
    const backlog = rowsOf(section('Tasks that are backlog'))
    const names = backlog.map((button) => within(button).getByRole('img', { name: /^Priority/ }).getAttribute('aria-label'))
    expect(names).toEqual(['Priority Low', 'Priority Deferred'])
  })

  it('open the finished group on a click and draw its rows', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: /Done, 1/ }))
    expect(screen.getByText('Store the passkey\'s public key')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /Done, 1/ }))
    expect(screen.queryByText('Store the passkey\'s public key')).not.toBeInTheDocument()
  })

  it('open the detail of the task that is chosen, and mark its row when the detail is closed again, and only that one', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    const [first] = rowsOf(section('Tasks that are in progress'))
    await user.click(first as HTMLElement)
    expect(screen.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Tasks or projects' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    const [again] = rowsOf(section('Tasks that are in progress'))
    expect(again).toHaveAttribute('aria-current', 'true')
    expect(rowsOf(section('Tasks that are next'))[0]).not.toHaveAttribute('aria-current')
  })

  it('stay on the choice that is pressed again, on both switches', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Tasks 4' }))
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(screen.getByRole('button', { name: 'List' }))
    expect(screen.getByRole('button', { name: 'List' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    expect(screen.getByRole('button', { name: 'List' })).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByRole('group', { name: 'Board of tasks' })).toBeInTheDocument()
  })

  it('take the keyboard: one Tab stop for a switch, arrows to move in it, and the choice that is on said and kept', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    const tasks = screen.getByRole('button', { name: 'Tasks 4' })
    const projects = screen.getByRole('button', { name: 'Projects 1' })
    expect(tasks).toHaveAttribute('tabindex', '0')
    expect(projects).toHaveAttribute('tabindex', '-1')
    tasks.focus()
    await user.keyboard('{ArrowRight}')
    await waitFor(() => expect(projects).toHaveFocus())
    expect(tasks).toHaveAttribute('aria-pressed', 'true')
    await user.keyboard('{Enter}')
    expect(projects).toHaveAttribute('aria-pressed', 'true')
    expect(tasks).toHaveAttribute('aria-pressed', 'false')
    await user.keyboard('{Enter}')
    expect(projects).toHaveAttribute('aria-pressed', 'true')
    await user.tab()
    expect(tasks).not.toHaveFocus()
    expect(projects).not.toHaveFocus()
  })

  it('count on the switch the tasks that are not done, and the projects', () => {
    show(oneTeam, 'top')
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: 'Projects 1' })).toHaveAttribute('aria-pressed', 'false')
  })
})

describe('the team of a task', () => {
  const twoTeams = (): OrgTicketsAnswer => {
    const other = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    return { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], { ...other, team: 'web', epics: [], withoutEpic: [{ ref: 'web#1', title: 'A web task', status: 'next', pullRequests: [] } as ShownTicket] }] }
  }
  const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))

  it('is named on each row only where the tasks come from more than one team', () => {
    show(chart, 'top', twoTeams())
    expect(screen.getByText('A web task')).toBeInTheDocument()
    expect(screen.getAllByText('Team Unit web')).toHaveLength(1)
    expect(screen.getAllByText('Team Unit app').length).toBeGreaterThan(0)
  })

  it('is, with the project and the person, a tag that carries its whole text as a title, since a narrow row cuts the tags before the title', async () => {
    const user = userEvent.setup()
    show(chart, 'top', twoTeams())
    const tagsOf = (row: HTMLElement) => [...row.querySelectorAll('.ut-tag')].filter((tag) => !/^PR /.test(tag.textContent ?? '')).map((tag) => [tag.textContent, tag.getAttribute('title')])
    const working = rowsOf(section('Tasks that are in progress'))[0] as HTMLElement
    expect(tagsOf(working)).toEqual([
      ['Sign in with a passkey', 'Sign in with a passkey'],
      ['Team Unit app', 'Team Unit app'],
      ['bob', 'bob'],
    ])
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    const project = screen.getAllByRole('button').find((button) => button.classList.contains('ut-project')) as HTMLElement
    expect(tagsOf(project)).toEqual([
      ['lead', 'lead'],
      ['Team Unit app', 'Team Unit app'],
    ])
  })

  it('is not named where one team has them, and the unit of one team shows that team’s tasks only', () => {
    show(chart, 'web', twoTeams())
    expect(screen.getByText('A web task')).toBeInTheDocument()
    expect(screen.queryByText('Team Unit web')).not.toBeInTheDocument()
    expect(screen.queryByText('Ask for a passkey on the sign-in page')).not.toBeInTheDocument()
  })
})

describe('a board that several teams of the unit read', () => {
  // The unit's own team reads the whole board, and the team under it reads its project of the same board again: the sample's project, its tasks.
  const sharedBoard = (): OrgTicketsAnswer => {
    const whole = { ...(answer.teams[0] as OrgTicketsAnswer['teams'][number]), team: 'dev' }
    const own = { ...(structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]), team: 'mobile', withoutEpic: [] }
    return { ...answer, teams: [whole, own] }
  }
  const onNode = (id: string, node: string, parent?: string): ChartUnit => ({ ...unit(id, parent), team: { node } })
  const projectRowsShown = () => screen.getAllByRole('button').filter((button) => button.classList.contains('ut-project'))

  it('shows each project and task once, counted once, the row naming the team nearest it and the detail every team that lists it', async () => {
    const user = userEvent.setup()
    show(chartOf(onNode('dev', 'https://alice.example'), onNode('mobile', 'https://alice.example', 'dev')), 'dev', sharedBoard())
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toBeInTheDocument()
    expect(rowsOf(section('Tasks that are in progress'))).toHaveLength(1)
    const working = rowsOf(section('Tasks that are in progress'))[0] as HTMLElement
    expect(within(working).getByText('Team Unit mobile')).toBeInTheDocument()
    expect(screen.queryByText('Team Unit dev and Unit mobile')).not.toBeInTheDocument()
    await user.click(working)
    expect(screen.getByText('Unit dev and Unit mobile')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    expect(projectRowsShown()).toHaveLength(1)
  })

  it('opens a task an address names by any team that lists it', () => {
    const chart = chartOf(onNode('dev', 'https://alice.example'), onNode('mobile', 'https://alice.example', 'dev'))
    const client = createApiClient(async (request) => createTestNode({ moreOrgs: false }).handle(request))
    window.localStorage.clear()
    render(
      <TabProviders client={client} locale="en">
        <TasksView chart={chart} unit="dev" answer={sharedBoard()} opening={{ task: 'mobile/app#13', back: { label: 'Alice', go: () => undefined } }} />
      </TabProviders>,
    )
    expect(screen.getByRole('button', { name: /Alice/ })).toBeInTheDocument()
  })

  it('shows a ticket once, counted once, when the teams that list it run on two nodes', async () => {
    const user = userEvent.setup()
    show(chartOf(onNode('dev', 'https://alice.example'), onNode('mobile', 'https://bob.example', 'dev')), 'dev', sharedBoard())
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toBeInTheDocument()
    expect(rowsOf(section('Tasks that are in progress'))).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    expect(projectRowsShown()).toHaveLength(1)
  })
})

describe('the filters', () => {
  /** The one icon button opens the panel of choices; each filter is a row of toggle chips in it, named by its group. */
  const openPanel = async (user: ReturnType<typeof userEvent.setup>): Promise<void> => {
    if (screen.queryByRole('group', { name: 'Priority' }) === null) await user.click(screen.getByRole('button', { name: /^Filter/ }))
  }
  const choose = async (user: ReturnType<typeof userEvent.setup>, group: string, choice: string): Promise<void> => {
    await openPanel(user)
    await user.click(within(screen.getByRole('group', { name: group })).getByRole('button', { name: choice }))
  }
  const applied = (): HTMLElement | null => screen.queryByRole('group', { name: 'Conditions applied' })

  it('are one icon button that opens the choices, and no native select', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    expect(document.querySelectorAll('.ut-filters select')).toHaveLength(0)
    expect(screen.queryByRole('combobox', { name: 'Priority' })).not.toBeInTheDocument()
    const button = screen.getByRole('button', { name: 'Filter' })
    expect(button).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('group', { name: 'Priority' })).not.toBeInTheDocument()
    await user.click(button)
    expect(button).toHaveAttribute('aria-expanded', 'true')
    for (const group of ['Priority', 'Assignee', 'Project']) expect(screen.getByRole('group', { name: group })).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Priority' })).getAllByRole('button').map((one) => one.textContent)).toEqual(['Highest', 'High', 'Medium', 'Low', 'Deferred', 'None'])
    expect(within(screen.getByRole('group', { name: 'Assignee' })).getAllByRole('button').map((one) => one.textContent)).toEqual(['No assignee', 'alice', 'bob'])
    expect(within(screen.getByRole('group', { name: 'Project' })).getAllByRole('button').map((one) => one.textContent)).toEqual(['In no project', 'Sign in with a passkey'])
  })

  it('narrow the list by priority, by assignee and by project, one choice for each', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await choose(user, 'Priority', 'Deferred')
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
    expect(screen.queryByText('Fix the date on the invoice page')).not.toBeInTheDocument()
    await choose(user, 'Priority', 'Deferred')
    expect(screen.getByText('Fix the date on the invoice page')).toBeInTheDocument()
    await choose(user, 'Assignee', 'bob')
    expect(screen.getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.queryByText('Try a dark theme')).not.toBeInTheDocument()
    await choose(user, 'Assignee', 'alice')
    expect(screen.queryByText('Ask for a passkey on the sign-in page')).not.toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Assignee' })).getByRole('button', { name: 'bob' })).toHaveAttribute('aria-pressed', 'false')
    expect(within(screen.getByRole('group', { name: 'Assignee' })).getByRole('button', { name: 'alice' })).toHaveAttribute('aria-pressed', 'true')
    await choose(user, 'Assignee', 'alice')
    await choose(user, 'Project', 'In no project')
    expect(screen.queryByText('Ask for a passkey on the sign-in page')).not.toBeInTheDocument()
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
    await choose(user, 'Project', 'Sign in with a passkey')
    expect(screen.getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.queryByText('Try a dark theme')).not.toBeInTheDocument()
  })

  it('stand as chips under the button, each with its group word but the two that stand alone, and each takes itself away', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    expect(applied()).not.toBeInTheDocument()
    await choose(user, 'Priority', 'High')
    await choose(user, 'Assignee', 'bob')
    await choose(user, 'Project', 'Sign in with a passkey')
    const chips = within(applied() as HTMLElement)
    expect(chips.getAllByRole('button').map((one) => one.getAttribute('aria-label'))).toEqual(['Remove Priority High', 'Remove Assignee bob', 'Remove Project Sign in with a passkey', null])
    expect(chips.getByText('Assignee bob')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter (3)' })).toBeInTheDocument()
    await user.click(chips.getByRole('button', { name: 'Remove Assignee bob' }))
    expect(screen.getByRole('button', { name: 'Filter (2)' })).toBeInTheDocument()
    expect(within(applied() as HTMLElement).queryByText('Assignee bob')).not.toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Assignee' })).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Assignee' })).getByRole('button', { name: 'bob' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('take away the priority, the assignee and the project each by its own chip, and leave the others', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    for (const [group, choice] of [['Priority', 'High'], ['Assignee', 'bob'], ['Project', 'Sign in with a passkey']] as const) await choose(user, group, choice)
    const names = (): string[] => within(applied() as HTMLElement).getAllByRole('button').map((one) => one.getAttribute('aria-label') ?? '').filter((name) => name !== '')
    await user.click(within(applied() as HTMLElement).getByRole('button', { name: 'Remove Project Sign in with a passkey' }))
    expect(names()).toEqual(['Remove Priority High', 'Remove Assignee bob'])
    await user.click(within(applied() as HTMLElement).getByRole('button', { name: 'Remove Priority High' }))
    expect(names()).toEqual(['Remove Assignee bob'])
  })

  it('swallow Escape only to close the panel: a chip, with the panel closed, leaves it to whatever is around', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await choose(user, 'Priority', 'High')
    const reached = vi.fn()
    document.addEventListener('keydown', reached)
    try {
      await user.keyboard('{Escape}')
      expect(screen.queryByRole('group', { name: 'Priority' })).not.toBeInTheDocument()
      expect(reached).not.toHaveBeenCalled()
      within(applied() as HTMLElement).getByRole('button', { name: 'Remove Priority High' }).focus()
      await user.keyboard('{Escape}')
      expect(reached).toHaveBeenCalledTimes(1)
    } finally {
      document.removeEventListener('keydown', reached)
    }
  })

  it('say the two choices that name nothing without a group word, as a chip', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await choose(user, 'Assignee', 'No assignee')
    await choose(user, 'Project', 'In no project')
    expect(within(applied() as HTMLElement).getByRole('button', { name: 'Remove No assignee' })).toHaveTextContent(/^No assignee$/)
    expect(within(applied() as HTMLElement).getByRole('button', { name: 'Remove In no project' })).toHaveTextContent(/^In no project$/)
  })

  it('are all removed by the one button of the chips when there are two or more, and by none when there is one', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await choose(user, 'Priority', 'Deferred')
    expect(within(applied() as HTMLElement).queryByRole('button', { name: 'Remove all' })).not.toBeInTheDocument()
    await choose(user, 'Assignee', 'bob')
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
    await user.click(within(applied() as HTMLElement).getByRole('button', { name: 'Remove all' }))
    expect(applied()).not.toBeInTheDocument()
    expect(screen.getByText('Fix the date on the invoice page')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).toBeInTheDocument()
  })

  it('say that nothing matches when the filters keep only a project whose tasks are all done', async () => {
    const user = userEvent.setup()
    const given = finishedAnswer()
    const team = given.teams[0]
    const finishedHigh = team?.epics[1]
    if (team === undefined || finishedHigh === undefined) throw new Error('the answer has two epics')
    const lowOpen = { ...(team.epics[0] as (typeof team.epics)[number]), effectivePriority: 'low' as const }
    show(oneTeam, 'top', { ...given, teams: [{ ...team, epics: [lowOpen, { ...finishedHigh, effectivePriority: 'highest' as const }] }] })
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    await choose(user, 'Priority', 'Highest')
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
  })

  it('say that nothing matches, with the way to remove the filters, and not that the unit has no tasks', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await choose(user, 'Priority', 'Highest')
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove the filters' }))
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
    expect(applied()).not.toBeInTheDocument()
  })

  it('are reached by keyboard: the button and each chip take Enter and Space, and Escape closes the panel and returns to the button', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.tab()
    const button = screen.getByRole('button', { name: 'Filter' })
    for (let step = 0; step < 6 && document.activeElement !== button; step += 1) await user.tab()
    expect(button).toHaveFocus()
    await user.keyboard('{Enter}')
    const chip = within(screen.getByRole('group', { name: 'Priority' })).getByRole('button', { name: 'Deferred' })
    chip.focus()
    await user.keyboard(' ')
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
    expect(screen.queryByText('Fix the date on the invoice page')).not.toBeInTheDocument()
    expect(chip).toHaveAttribute('aria-pressed', 'true')
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('group', { name: 'Priority' })).not.toBeInTheDocument()
    expect(button).toHaveFocus()
    expect(button).toHaveAttribute('aria-expanded', 'false')
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
  })

  it('offer no choice of a task in no project on the projects, and narrow them by the choices that remain', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: /^Projects/ }))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    const panel = within(document.querySelector('.ut-fpanel') as HTMLElement)
    expect(within(panel.getByRole('group', { name: 'Project' })).getAllByRole('button').map((one) => one.textContent)).toEqual(['Sign in with a passkey'])
    await user.click(within(panel.getByRole('group', { name: 'Priority' })).getByRole('button', { name: 'Low' }))
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
    await user.click(within(panel.getByRole('group', { name: 'Priority' })).getByRole('button', { name: 'Low' }))
    expect(screen.queryByText('No task matches the filters.')).not.toBeInTheDocument()
  })

  it('say their words in Japanese', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'ja')
    await user.click(screen.getByRole('button', { name: '絞り込み' }))
    await user.click(within(screen.getByRole('group', { name: '優先度' })).getByRole('button', { name: '後回し' }))
    await user.click(within(screen.getByRole('group', { name: '担当' })).getByRole('button', { name: 'bob' }))
    await user.click(within(screen.getByRole('group', { name: 'プロジェクト' })).getByRole('button', { name: 'プロジェクトなし' }))
    const chips = within(screen.getByRole('group', { name: 'かけている条件' }))
    expect(chips.getByRole('button', { name: '優先度 後回しを外す' })).toHaveTextContent('優先度 後回し')
    expect(chips.getByRole('button', { name: '担当 bobを外す' })).toHaveTextContent('担当 bob')
    expect(chips.getByRole('button', { name: 'プロジェクトなしを外す' })).toBeInTheDocument()
    expect(chips.getByRole('button', { name: 'すべて外す' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '絞り込み（3）' })).toBeInTheDocument()
  })
})

describe('a group of many tasks', () => {
  const many = (count: number): OrgTicketsAnswer => {
    const team = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const tasks: ShownTicket[] = Array.from({ length: count }, (_, index) => ({ ref: `app#${100 + index}`, title: `Task ${index}`, status: 'next', pullRequests: [] }))
    return { ...answer, teams: [{ ...team, epics: [], withoutEpic: tasks }] }
  }

  it(`shows ${PAGE} rows, then "N more" with N the rest, at most ${PAGE}, until every row is there`, async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', many(120))
    const group = () => within(section('Tasks that are next'))
    expect(group().getAllByRole('listitem')).toHaveLength(PAGE)
    await user.click(group().getByRole('button', { name: '50 more' }))
    expect(group().getAllByRole('listitem')).toHaveLength(2 * PAGE)
    await user.click(group().getByRole('button', { name: '20 more' }))
    expect(group().getAllByRole('listitem')).toHaveLength(120)
    expect(group().queryByRole('button', { name: /more$/ })).not.toBeInTheDocument()
  })
})

describe('the projects', () => {
  it('are a list with the state, the priority, the lead and how many of the tasks are done, as a gauge that shows its whole', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    const row = within(screen.getByRole('button', { name: /Sign in with a passkey/ }))
    expect(row.getByRole('img', { name: 'In progress' })).toBeInTheDocument()
    expect(row.getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
    expect(row.getByText('lead')).toBeInTheDocument()
    expect(row.getByRole('meter', { name: 'Tasks done in Sign in with a passkey' })).toHaveAttribute('aria-valuenow', '1')
    expect(row.getByRole('meter')).toHaveAttribute('aria-valuemax', '3')
    expect(row.getByText('1 of 3')).toBeInTheDocument()
  })
})

describe('a unit with nothing to show', () => {
  const empty = (): OrgTicketsAnswer => ({ ...answer, teams: [{ ...(answer.teams[0] as OrgTicketsAnswer['teams'][number]), epics: [], withoutEpic: [] }] })

  it('says it has no tasks when its team answered with none', () => {
    show(oneTeam, 'top', empty())
    expect(screen.getByText('No tasks')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('says that a unit has no team, in the owner’s sentence, and does not call it an empty board', () => {
    show(chartOf(unit('top'), unit('lone')), 'lone')
    expect(screen.getByText('This unit has no team')).toBeInTheDocument()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('names a team that did not answer, without the node’s reason, and does not call its unit empty', () => {
    const given = { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer' }] }
    show(oneTeam, 'top', given)
    expect(screen.getByText('These teams’ tasks are not here:')).toBeInTheDocument()
    expect(screen.getByText('Unit app could not be read')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
  })

  it('names a team that the answer names neither way as missing, with a sentence of its own, and never as an empty unit', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [] })
    expect(screen.getByText('These teams’ tasks are not here:')).toBeInTheDocument()
    expect(screen.getByText('The node’s answer did not include Unit app.')).toBeInTheDocument()
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
    expect(screen.queryByText('This unit has no team')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('says why a team did not answer by the code the node gave, and never the node’s own text', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer', code: 'notServed' }] })
    expect(screen.getByText('Unit app could not be read. The team’s node does not offer what was asked.')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
  })

  it('says a team could not be read, and no more, for a code this client does not know', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer', code: 'unknown' }] })
    expect(screen.getByText('Unit app could not be read')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
  })

  it('names the team that did not answer above the tasks of the one that did', () => {
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    show(chart, 'top', { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer' }] })
    expect(screen.getByText('Unit web could not be read')).toBeInTheDocument()
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
  })
})

describe('in Japanese', () => {
  it('says the states, the priorities and the switch with the owner’s words', () => {
    show(oneTeam, 'top', answer, 'ja')
    expect(screen.getByRole('button', { name: 'タスク 4' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'プロジェクト 1' })).toBeInTheDocument()
    const heads = screen.getAllByRole('button').filter((button) => button.classList.contains('ut-group-head')).map((button) => button.textContent)
    expect(heads).toEqual(['作業中、1', '次にやる、1', 'バックログ、2', '完了、1'])
    expect(screen.getAllByRole('img', { name: '優先度 高' }).length).toBeGreaterThan(0)
    expect(screen.getAllByText('担当なし', { selector: '.ut-tag' }).length).toBeGreaterThan(0)
  })

  it('says that a unit has no tasks, with nothing more', () => {
    show(oneTeam, 'top', { ...answer, teams: [{ ...(answer.teams[0] as OrgTicketsAnswer['teams'][number]), epics: [], withoutEpic: [] }] }, 'ja')
    expect(screen.getByText('タスクはありません')).toBeInTheDocument()
    expect(screen.queryByText('チームのボードにタスクができると、ここに並びます。')).not.toBeInTheDocument()
  })

  it('says that a team is missing, and that no team runs a unit', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [] }, 'ja')
    expect(screen.getByText('次のチームのタスクはここにありません:')).toBeInTheDocument()
    expect(screen.getByText('Unit app は、ノードの答えにありませんでした')).toBeInTheDocument()
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer' }] }, 'ja')
    expect(screen.getByText('Unit app を読めませんでした')).toBeInTheDocument()
    expect(screen.queryByText(/did not answer/)).not.toBeInTheDocument()
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer', code: 'refused' }] }, 'ja')
    expect(screen.getByText('Unit app を読めませんでした。チームのノードがエラーを返しました。')).toBeInTheDocument()
    show(chartOf(unit('lone')), 'lone', answer, 'ja')
    expect(screen.getByText('このチームには、エージェントのチームがありません')).toBeInTheDocument()
    expect(screen.getByText('エージェントのチームができると、そのボードのタスクが、ここに並びます。')).toBeInTheDocument()
  })
})

const board = () => screen.getByRole('group', { name: 'Board of tasks' })
const detail = () => within(document.querySelector('.ut-detail') as HTMLElement)
const columnOf = (name: string) => within(board()).getByRole('region', { name })
const itemsOf = (column: HTMLElement) => within(column).getAllByRole('button')

describe('the board', () => {
  it('has a column for each state from what is being worked on to what waits, the finished ones only when asked for', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    const heads = within(board()).getAllByRole('heading', { level: 3 }).map((head) => head.textContent)
    expect(heads).toEqual(['In progress, 1', 'Waiting for release, 0', 'Next, 1', 'Backlog, 2'])
    await user.click(screen.getByRole('checkbox', { name: 'Show the done column too' }))
    expect(within(board()).getAllByRole('heading', { level: 3 }).map((head) => head.textContent).at(-1)).toBe('Done, 1')
    await user.click(screen.getByRole('checkbox', { name: 'Show the done column too' }))
    expect(within(board()).queryByText('Done, 1')).not.toBeInTheDocument()
  })

  it('draws an item with its priority, reference, who holds it and its title, and no project or pull request', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    const item = within(itemsOf(columnOf('Tasks that are in progress'))[0] as HTMLElement)
    expect(item.getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
    expect(item.getByText('app#13')).toBeInTheDocument()
    expect(item.getByText('bob')).toBeInTheDocument()
    expect(item.getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(item.queryByText('Sign in with a passkey')).not.toBeInTheDocument()
    expect(item.queryByText(/^PR /)).not.toBeInTheDocument()
    expect(within(itemsOf(columnOf('Tasks that are next'))[0] as HTMLElement).getByText('No assignee')).toBeInTheDocument()
  })

  it('names the team on a third line only where tasks come from more than one team', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    const other = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const two = { ...answer, teams: [answer.teams[0] as OrgTicketsAnswer['teams'][number], { ...other, team: 'web', epics: [], withoutEpic: [{ ref: 'web#1', title: 'A web task', status: 'next', pullRequests: [] } as ShownTicket] }] }
    show(chart, 'top', two)
    await user.click(screen.getByRole('button', { name: 'Board' }))
    expect(within(board()).getByText('Unit web')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'List' }))
    show(oneTeam, 'top')
    await user.click(screen.getAllByRole('button', { name: 'Board' })[1] as HTMLElement)
    expect(within(board()).queryByText('Unit app')).not.toBeInTheDocument()
  })

  it('shows 40 items of a column and counts the rest', async () => {
    const user = userEvent.setup()
    const team = structuredClone(answer.teams[0]) as unknown as OrgTicketsAnswer['teams'][number]
    const many: ShownTicket[] = Array.from({ length: 45 }, (_, index) => ({ ref: `app#${100 + index}`, title: `Task ${index}`, status: 'next', pullRequests: [] }))
    show(oneTeam, 'top', { ...answer, teams: [{ ...team, epics: [], withoutEpic: many }] })
    await user.click(screen.getByRole('button', { name: 'Board' }))
    expect(itemsOf(columnOf('Tasks that are next'))).toHaveLength(40)
    expect(within(columnOf('Tasks that are next')).getByText('5 more')).toBeInTheDocument()
  })

  it('opens the detail of an item, and the filters narrow the board as they narrow the list', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Assignee' })).getByRole('button', { name: 'bob' }))
    expect(itemsOf(columnOf('Tasks that are in progress'))).toHaveLength(1)
    expect(within(columnOf('Tasks that are next')).queryAllByRole('button')).toHaveLength(0)
    await user.click(itemsOf(columnOf('Tasks that are in progress'))[0] as HTMLElement)
    expect(screen.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    expect(board()).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove Assignee bob' })).toBeInTheDocument()
  })

  it('says its words in Japanese', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'ja')
    await user.click(screen.getByRole('button', { name: 'ボード' }))
    expect(screen.getByRole('checkbox', { name: '完了の列も出す' })).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'タスクのボード' })).getAllByRole('heading', { level: 3 }).map((head) => head.textContent)).toEqual(['作業中、1', 'リリース待ち、0', '次にやる、1', 'バックログ、2'])
  })
})

// Read when it is called, not once when the file is loaded: a test that starts late on a busy machine would be drawn a minute older than the minutes it names.
const ago = (minutes: number): string => new Date(Date.now() - minutes * 60_000).toISOString()
const EVENTS: ActivityEvent[] = [
  { id: 'e-1', at: ago(50), kind: 'statusChanged', ref: 'app#13', title: 'Ask for a passkey on the sign-in page', from: 'next', to: 'inProgress', epic: 'app#10' },
  { id: 'e-2', at: ago(20), kind: 'prOpened', ref: 'acme/app#41', title: 'feat(web): ask for a passkey', by: 'bob', issue: 'app#13', epic: 'app#10' },
  { id: 'e-3', at: ago(10), kind: 'itemAdded', ref: 'app#20', title: 'Fix the date on the invoice page' },
]

describe('the detail of a task', () => {
  it('draws its reference, its title, where the text is, and the properties: state, priority, holder, project, team, pull requests', async () => {
    const user = userEvent.setup()
    show(chartOf(unit('top'), unit('app', 'top', true)), 'top')
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(detail().getByText('app#13')).toBeInTheDocument()
    expect(detail().getByText('Its text is on the board (a GitHub issue).')).toBeInTheDocument()
    const props = within(screen.getByRole('complementary', { name: 'Properties' }))
    expect(props.getByText('In progress')).toBeInTheDocument()
    expect(props.getByText('High')).toBeInTheDocument()
    expect(props.getByText('bob')).toBeInTheDocument()
    expect(props.getByRole('button', { name: 'Sign in with a passkey' })).toBeInTheDocument()
    expect(props.getByText('Unit app')).toBeInTheDocument()
    expect(props.getByText('1 open')).toBeInTheDocument()
    expect(props.getByText('5')).toBeInTheDocument()
  })

  it('says none for a task in no project, with no pull request, and draws no points when there are none, and the points when there are', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(rowsOf(section('Tasks that are backlog'))[1] as HTMLElement)
    let props = within(screen.getByRole('complementary', { name: 'Properties' }))
    expect(props.getAllByText('None')).toHaveLength(2)
    expect(props.getByText('Deferred')).toBeInTheDocument()
    expect(props.queryByText('Points')).not.toBeInTheDocument()
    expect(props.getByText('No assignee')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    await user.click(rowsOf(section('Tasks that are next'))[0] as HTMLElement)
    props = within(screen.getByRole('complementary', { name: 'Properties' }))
    expect(props.getByText('Points')).toBeInTheDocument()
    expect(props.getByText('1')).toBeInTheDocument()
  })

  it('lists what happened to the task in the last six hours, newest first, and not what happened to others', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', EVENTS)
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    const list = within(await screen.findByRole('region', { name: 'Activity' }))
    const lines = (await list.findAllByRole('listitem')).map((item) => item.textContent)
    expect(lines).toHaveLength(2)
    expect(lines[0]).toContain('bob opened a pull request.')
    expect(lines[1]).toContain('Went from Next to In progress.')
    expect(list.queryByText(/Added/)).not.toBeInTheDocument()
  })

  it('says that nothing happened in the last six hours when nothing did, and that the activity could not be read when it could not', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [])
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('Nothing has happened in the last 6 hours.')).toBeInTheDocument()
  })

  it('says each kind of event of the task in its words: added, moved, a pull request opened and one merged', async () => {
    const user = userEvent.setup()
    const all: ActivityEvent[] = [
      { id: 'k-1', at: ago(50), kind: 'itemAdded', ref: 'app#13', title: 'Ask', assignee: 'bob' },
      { id: 'k-2', at: ago(40), kind: 'statusChanged', ref: 'app#13', title: 'Ask', from: 'next', to: 'inProgress' },
      { id: 'k-3', at: ago(30), kind: 'prOpened', ref: 'acme/app#41', title: 'feat', by: 'bob', issue: 'app#13' },
      { id: 'k-4', at: ago(20), kind: 'prMerged', ref: 'acme/app#41', title: 'feat', by: 'carol', issue: 'app#13', leadSeconds: 600 },
    ]
    show(oneTeam, 'top', answer, 'en', all)
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    const list = within(await screen.findByRole('region', { name: 'Activity' }))
    const lines = (await list.findAllByRole('listitem')).map((item) => item.textContent)
    expect(lines).toHaveLength(4)
    // The time and the words are two words, not one.
    expect(lines).toEqual(['20 minutes ago carol merged a pull request.', '30 minutes ago bob opened a pull request.', '40 minutes ago Went from Next to In progress.', '50 minutes ago Added, for bob.'])
  })

  it('says that nothing happened to a task none of whose events are in a whole answer that holds those of others', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', EVENTS)
    await user.click(rowsOf(section('Tasks that are backlog'))[0] as HTMLElement)
    expect(await screen.findByText('Nothing has happened in the last 6 hours.')).toBeInTheDocument()
  })

  it('does not take a read that failed for nothing having happened', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', 'fails')
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('The activity could not be read.')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
  })

  it('goes to the project it belongs to, and the way back from there names the task and returns to it', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    await user.click(screen.getByRole('button', { name: 'Sign in with a passkey' }))
    expect(screen.getByRole('heading', { level: 2, name: 'Sign in with a passkey' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: '‹ app#13' }))
    expect(screen.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    expect(screen.getByRole('group', { name: 'Tasks or projects' })).toBeInTheDocument()
  })

  it('says its words in Japanese', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'ja', [])
    await user.click(rowsOf(section('作業中のタスク'))[0] as HTMLElement)
    expect(screen.getByText('本文は、ボード（GitHub の issue）にあります。')).toBeInTheDocument()
    expect(await screen.findByText('直近 6 時間の動きは、ありません。')).toBeInTheDocument()
    expect(within(screen.getByRole('complementary', { name: '性質' })).getByText('1 件が開いています')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'タスクを閉じる' })).toBeInTheDocument()
  })
})

describe('the detail of a project', () => {
  async function opened(locale: 'en' | 'ja' = 'en') {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, locale)
    await user.click(screen.getByRole('button', { name: locale === 'en' ? 'Projects 1' : 'プロジェクト 1' }))
    await user.click(screen.getByRole('button', { name: /Sign in with a passkey/ }))
    return user
  }

  it('shows how far it is: a gauge that shows its whole, and the tally of what is done and what is left', async () => {
    await opened()
    expect(detail().getByRole('meter', { name: '1 of 3 tasks done' })).toHaveAttribute('aria-valuemax', '3')
    expect(detail().getByText('3 tasks (100%)')).toBeInTheDocument()
    expect(detail().getByText('1 done, 2 left')).toBeInTheDocument()
  })

  it('lists its tasks by state, the finished ones folded, and opens one of them, with the way back naming the project', async () => {
    const user = await opened()
    expect(screen.getAllByRole('button').filter((button) => button.classList.contains('ut-group-head')).map((head) => head.textContent)).toEqual(['In progress, 1', 'Backlog, 1', 'Done, 1'])
    await user.click(screen.getByText('Ask for a passkey on the sign-in page'))
    expect(screen.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: '‹ Project' }))
    expect(screen.getByRole('heading', { level: 2, name: 'Sign in with a passkey' })).toBeInTheDocument()
  })

  it('has its state, priority, lead and team, and says that it has no aim where the team’s plan names none', async () => {
    await opened()
    const props = within(screen.getByRole('complementary', { name: 'Properties' }))
    expect(props.getByText('In progress')).toBeInTheDocument()
    expect(props.getByText('High')).toBeInTheDocument()
    expect(props.getByText('lead')).toBeInTheDocument()
    expect(props.getByText('Unit app')).toBeInTheDocument()
    expect(await props.findByText('This project has no aim yet.')).toBeInTheDocument()
  })

  it('says its words in Japanese, the aim included', async () => {
    await opened('ja')
    expect(screen.getByText('1 件完了'.replace('1 件完了', '完了 1 件、残り 2 件'))).toBeInTheDocument()
    expect(await screen.findByText('このプロジェクトの狙いはまだありません。')).toBeInTheDocument()
  })
})

describe('the priority of a task in its detail', () => {
  const priority = (name = 'Properties') => within(screen.getByRole('complementary', { name }))

  it('is a choice of five, as it is now, where the board gave the task a target and the node takes priorities', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    const choice = await priority().findByRole('combobox', { name: 'Priority' })
    expect(choice).toHaveValue('high')
    expect(within(choice).getAllByRole('option').map((option) => option.textContent)).toEqual(['Highest', 'High', 'Medium', 'Low', 'Deferred'])
  })

  it('sends the pick as the decision the tasks screen sends, for the task’s own target and the team that reports it, and shows the old value until the node says the new', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    await user.selectOptions(await priority().findByRole('combobox', { name: 'Priority' }), 'low')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ org: 'acme', team: 'app', answerWith: { kind: 'prioritize', target: 'app#13' }, choice: 'low', choiceLabel: 'Low' })
    expect(node.envelopes()[0]?.body).toMatchObject({ kind: 'prioritize', target: 'app#13', payload: { text: '', choice: 'low' } })
    expect(priority().getByRole('combobox', { name: 'Priority' })).toHaveValue('high')
  })

  it('does not offer none: a task that has no priority shows None as what it is, not as a pick', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are next'))[0] as HTMLElement)
    const choice = await priority().findByRole('combobox', { name: 'Priority' })
    expect(choice).toHaveValue('')
    expect(within(choice).getAllByRole('option').map((option) => option.textContent)).toEqual(['None', 'Highest', 'High', 'Medium', 'Low', 'Deferred'])
    expect(within(choice).getByRole('option', { name: 'None' })).toBeDisabled()
  })

  it('is an icon and a word with a sentence that says so, where the node does not take priorities', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], {})
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('(This board cannot change it from here.)')).toBeInTheDocument()
    expect(priority().queryByRole('combobox', { name: 'Priority' })).not.toBeInTheDocument()
    expect(priority().getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
  })

  it('is the same for a task the board gave no target for, even on a node that takes priorities', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are backlog'))[0] as HTMLElement)
    expect(await screen.findByText('(This board cannot change it from here.)')).toBeInTheDocument()
    expect(priority().queryByRole('combobox', { name: 'Priority' })).not.toBeInTheDocument()
  })

  it('says that the project’s value is what counts when the task has none of its own', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('What counts now is the project’s “High”.')).toBeInTheDocument()
  })

  it('says its words in Japanese', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'ja', [], { prioritize: true })
    await user.click(rowsOf(section('作業中のタスク'))[0] as HTMLElement)
    const choice = await priority('性質').findByRole('combobox', { name: '優先度' })
    expect(within(choice).getAllByRole('option').map((option) => option.textContent)).toEqual(['最優先', '高', '中', '低', '後回し'])
    expect(screen.getByText('いま効いているのは、プロジェクトの「高」')).toBeInTheDocument()
  })
})

describe('what the node has not said yet', () => {
  const properties = () => within(screen.getByRole('complementary', { name: 'Properties' }))

  it('does not say that the priority cannot be changed while the node has not said what it takes, or when it cannot be read', async () => {
    const user = userEvent.setup()
    for (const aboutIs of ['never', 'fails'] as const) {
      show(oneTeam, 'top', answer, 'en', [], { prioritize: true }, { aboutIs })
      await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
      await properties().findByText('High')
      await new Promise((resolve) => setTimeout(resolve, 150))
      expect(screen.queryByText('(This board cannot change it from here.)')).not.toBeInTheDocument()
      expect(properties().queryByRole('combobox', { name: 'Priority' })).not.toBeInTheDocument()
      cleanup()
    }
  })

  it('says it at once where the board gave the task no place for a priority, though the node has not said what it takes', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true }, { aboutIs: 'never' })
    await user.click(rowsOf(section('Tasks that are backlog'))[0] as HTMLElement)
    expect(await screen.findByText('(This board cannot change it from here.)')).toBeInTheDocument()
  })

  it('says it where the board gave the task no place for a priority, whatever the node says', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are backlog'))[0] as HTMLElement)
    expect(await screen.findByText('(This board cannot change it from here.)')).toBeInTheDocument()
  })

  it('does not take a cut answer of the activity for nothing having happened', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], {}, { isCut: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('The last 6 hours hold more than the node gives at once, so the newest may be missing here.')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in the last 6 hours.')).not.toBeInTheDocument()
  })

  it('says a cut answer beside the events it did give', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', EVENTS, {}, { isCut: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText(/asked for a passkey|Opened a pull request|opened/i)).toBeInTheDocument()
    expect(screen.getByText('The last 6 hours hold more than the node gives at once, so the newest may be missing here.')).toBeInTheDocument()
  })

  it('says nothing has happened only for an answer that is whole', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [])
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByText('Nothing has happened in the last 6 hours.')).toBeInTheDocument()
    expect(screen.queryByText(/hold more than the node gives/)).not.toBeInTheDocument()
  })

  it('is back at the list when the task that is open is no longer in the answer, with the team that is missing named', async () => {
    const user = userEvent.setup()
    const view = show(oneTeam, 'top')
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    expect(await screen.findByRole('complementary', { name: 'Properties' })).toBeInTheDocument()
    view.again({ ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer' }] })
    expect(await screen.findByText('Unit app could not be read')).toBeVisible()
    expect(screen.queryByRole('complementary', { name: 'Properties' })).not.toBeInTheDocument()
  })

  it('does not say that the project’s priority counts for a task that has one of its own', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are backlog'))[1] as HTMLElement)
    expect(await screen.findByRole('combobox', { name: 'Priority' })).toHaveValue('deferred')
    expect(screen.queryByText(/What counts now is the project/)).not.toBeInTheDocument()
  })

  it('offers to clear the own priority of a task in a project as taking the project’s', async () => {
    const user = userEvent.setup()
    const team = answer.teams[0] as OrgTicketsAnswer['teams'][number]
    const withOwn = (one: ShownTicket): ShownTicket => (one.ref === 'app#13' ? { ...one, priority: 'low', effectivePriority: 'low' } : one)
    show(oneTeam, 'top', { ...answer, teams: [{ ...team, epics: team.epics.map((epic) => ({ ...epic, children: epic.children.map(withOwn) })) }] }, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are in progress'))[0] as HTMLElement)
    const inProject = await screen.findByRole('combobox', { name: 'Priority' })
    await waitFor(() => expect(inProject).toHaveValue('low'))
    expect(within(inProject).getAllByRole('option').at(-1)).toHaveTextContent(/^Clear it \(take the project’s\)$/)
  })

  it('offers to clear the own priority of a task in no project as clearing it, since there is nothing to take', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(rowsOf(section('Tasks that are backlog'))[1] as HTMLElement)
    const choice = await screen.findByRole('combobox', { name: 'Priority' })
    await waitFor(() => expect(choice).toHaveValue('deferred'))
    expect(within(choice).getAllByRole('option').at(-1)).toHaveTextContent(/^Clear it$/)
  })

  it('draws no team line on a card of a board of one team', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    expect(within(board()).queryByText('Unit app')).not.toBeInTheDocument()
  })
})

describe('the priority of a project in its detail', () => {
  const openProject = async (options: Parameters<typeof createTestNode>[0], node: { aboutIs?: 'never' | 'fails' } = {}) => {
    const user = userEvent.setup()
    show(oneTeam, 'top', answer, 'en', [], options, node)
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    await user.click(screen.getByRole('button', { name: /Sign in with a passkey/ }))
    return within(await screen.findByRole('complementary', { name: 'Properties' }))
  }

  it('is a choice where the board gave the project a target and the node takes priorities', async () => {
    const properties = await openProject({ prioritize: true })
    expect(await properties.findByRole('combobox', { name: 'Priority' })).toHaveValue('high')
  })

  it('offers to clear the project’s own priority as clearing it: a project has nothing above it to take', async () => {
    const properties = await openProject({ prioritize: true })
    const choice = await properties.findByRole('combobox', { name: 'Priority' })
    await waitFor(() => expect(choice).toBeEnabled())
    expect(within(choice).getAllByRole('option').at(-1)).toHaveTextContent(/^Clear it$/)
  })

  it('sends the pick for the project’s own target, in the org and the team that report it', async () => {
    const user = userEvent.setup()
    const { node } = show(oneTeam, 'top', answer, 'en', [], { prioritize: true })
    await user.click(screen.getByRole('button', { name: 'Projects 1' }))
    await user.click(screen.getByRole('button', { name: /Sign in with a passkey/ }))
    const properties = within(await screen.findByRole('complementary', { name: 'Properties' }))
    await user.selectOptions(await properties.findByRole('combobox', { name: 'Priority' }), 'low')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ org: 'acme', team: 'app', answerWith: { kind: 'prioritize', target: 'app#10' }, choice: 'low' })
  })

  it('is the icon, the word and the sentence that it cannot be changed from here, once the node has said it does not take priorities', async () => {
    const properties = await openProject({})
    expect(await properties.findByText('(This board cannot change it from here.)')).toBeInTheDocument()
    expect(properties.getByText('High')).toBeInTheDocument()
    expect(properties.queryByRole('combobox', { name: 'Priority' })).not.toBeInTheDocument()
  })

  it('says nothing of it while the node has not answered what it takes', async () => {
    const properties = await openProject({ prioritize: true }, { aboutIs: 'never' })
    await properties.findByText('High')
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(screen.queryByText('(This board cannot change it from here.)')).not.toBeInTheDocument()
  })
})
