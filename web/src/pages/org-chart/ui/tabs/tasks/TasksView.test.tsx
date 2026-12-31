import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import type { OrgTicketsAnswer, ShownTicket } from '@/api/ticketsAnswers'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'
import { show, unit, chartOf, answer, oneTeam, rowsOf, section, views, headsOf, finishedAnswer, type ChartUnit } from './tasksViewFixture'

beforeAll(() => loadTaskParts())

describe('the projects of a unit', () => {
  it('leave out a project whose tasks are all done', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top', finishedAnswer())
    await user.click(screen.getByRole('button', { name: 'Projects' }))
    const names = screen.getAllByRole('button').filter((button) => button.classList.contains('ut-project') && !button.classList.contains('ut-project-head'))
    expect(names.map((one) => one.textContent)).toEqual([expect.stringContaining('Sign in with a passkey')])
    expect(screen.queryByText('Finished project')).not.toBeInTheDocument()
  })
})

describe('the tasks of a unit', () => {
  it('are in groups by state, in the order of the tab, with the count of each and the finished ones folded', () => {
    show(oneTeam, 'top')
    expect(headsOf()).toEqual(['In progress, 1', 'Next, 1', 'Backlog, 2', 'Done, 1'])
    expect(screen.getByRole('button', { name: 'Done, 1' })).toHaveAttribute('aria-expanded', 'false')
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
    expect(views()).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    const [again] = rowsOf(section('Tasks that are in progress'))
    expect(again).toHaveAttribute('aria-current', 'true')
    expect(rowsOf(section('Tasks that are next'))[0]).not.toHaveAttribute('aria-current')
  })

  it('stay in the view that is pressed again, and leave it for another', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'List' }))
    expect(screen.getByRole('button', { name: 'List' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(screen.getByRole('button', { name: 'Board' }))
    expect(screen.getByRole('button', { name: 'List' })).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByRole('group', { name: 'Board of tasks' })).toBeInTheDocument()
  })

  it('take the keyboard: one Tab stop for the row of views, arrows to move in it, and the view that is on said and kept', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    const projects = screen.getByRole('button', { name: 'Projects' })
    const list = screen.getByRole('button', { name: 'List' })
    expect(within(views()).getAllByRole('button').filter((button) => button.tabIndex === 0)).toHaveLength(1)
    act(() => projects.focus())
    await user.keyboard('{ArrowRight}')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Milestones' })).toHaveFocus())
    await user.keyboard('{ArrowRight}')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Iterations' })).toHaveFocus())
    await user.keyboard('{ArrowRight}')
    await waitFor(() => expect(list).toHaveFocus())
    await user.keyboard('{ArrowLeft}{ArrowLeft}{ArrowLeft}')
    await waitFor(() => expect(projects).toHaveFocus())
    expect(list).toHaveAttribute('aria-pressed', 'true')
    await user.keyboard('{Enter}')
    expect(projects).toHaveAttribute('aria-pressed', 'true')
    expect(list).toHaveAttribute('aria-pressed', 'false')
    await user.keyboard('{Enter}')
    expect(projects).toHaveAttribute('aria-pressed', 'true')
    await user.tab()
    expect(views()).not.toContainElement(document.activeElement as HTMLElement)
  })

  it('are shown in one row of views, each with its icon, and the row counts nothing', () => {
    show(oneTeam, 'top')
    const shown = within(views()).getAllByRole('button')
    expect(shown.map((button) => button.textContent)).toEqual(['Tree', 'Board', 'Projects', 'Milestones', 'Iterations', 'List'])
    expect(shown.filter((button) => button.querySelector('svg.icon') === null)).toEqual([])
    expect(shown.filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.textContent)).toEqual(['List'])
  })

  it('keep the filters from one view to the next, and give each what is its own beside them', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    const own = () => [screen.queryByRole('group', { name: 'State' }) !== null, screen.queryByRole('checkbox', { name: 'Show the done column too' }) !== null]
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Assignee' })).getByRole('button', { name: 'bob' }))
    for (const [view, has] of [['Tree', [true, false]], ['Board', [false, true]], ['Projects', [false, false]], ['List', [false, false]]] as const) {
      await user.click(screen.getByRole('button', { name: view }))
      expect(own(), view).toEqual(has)
      expect(screen.getByRole('button', { name: 'Remove Assignee bob' })).toBeInTheDocument()
    }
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
    await user.click(screen.getByRole('button', { name: 'Projects' }))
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
    expect(headsOf()).toEqual(['In progress, 1', 'Next, 1', 'Backlog, 2', 'Done, 1'])
    expect(rowsOf(section('Tasks that are in progress'))).toHaveLength(1)
    const working = rowsOf(section('Tasks that are in progress'))[0] as HTMLElement
    expect(within(working).getByText('Team Unit mobile')).toBeInTheDocument()
    expect(screen.queryByText('Team Unit dev and Unit mobile')).not.toBeInTheDocument()
    await user.click(working)
    expect(screen.getByText('Unit dev and Unit mobile')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close the task' }))
    await user.click(screen.getByRole('button', { name: 'Projects' }))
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
    expect(headsOf()).toEqual(['In progress, 1', 'Next, 1', 'Backlog, 2', 'Done, 1'])
    expect(rowsOf(section('Tasks that are in progress'))).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Projects' }))
    expect(projectRowsShown()).toHaveLength(1)
  })
})
