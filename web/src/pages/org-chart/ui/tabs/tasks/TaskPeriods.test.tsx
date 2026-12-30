import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ShownTicket, TeamTickets } from '@/api/ticketsAnswers'
import { loadTaskParts } from './parts'
import { answer, chartOf, oneTeam, show, unit, views } from './tasksViewFixture'

beforeAll(() => loadTaskParts())
afterEach(() => vi.useRealTimers())

const ticket = (ref: string, extra: Partial<ShownTicket> = {}): ShownTicket => ({ ref, title: ref, status: 'next', pullRequests: [], ...extra })
const team = (extra: Partial<TeamTickets>): TeamTickets => ({
  org: 'acme', team: 'app', generatedAt: answer.generatedAt, epics: [], withoutEpic: [ticket('Alone')], ...extra,
})
const milestone = { id: 'm', title: 'Launch', tasks: { done: 7, total: 9 }, due: '2026-12-20' }
const iteration = { id: 'i', title: 'Round one', start: '2026-12-15', end: '2026-12-31' }
const blocked = { reason: 'external', since: '2026-12-16' } as const
const board = team({
  milestones: [milestone], iterations: [iteration], tracker: 'github',
  epics: [{ ...ticket('Project one'), children: [ticket('Intermediate'), ticket('Leaf', { parent: 'Intermediate', milestone: 'm', iteration: 'i', blocked })] }],
})
const given = { ...answer, teams: [board] }
const button = (name: string) => screen.getByRole('button', { name })
const omittedInEnglish = 'The tasks of Unit web are not shown here: there is no information on their milestones and iterations.'

describe('tasks by milestone and iteration', () => {
  it('opens the named groups by keyboard and draws the count of the board and each task under its parents', async () => {
    vi.useFakeTimers({ toFake: ['Date'] }).setSystemTime(new Date(2026, 11, 25, 12))
    const user = userEvent.setup()
    show(oneTeam, 'top', given)
    button('Milestones').focus()
    await user.keyboard('{Enter}')
    const group = within(screen.getByRole('region', { name: 'Launch' }))
    expect(screen.getByRole('group', { name: 'State' })).toBeVisible()
    expect(group.getByText('Intermediate')).toBeVisible()
    expect(group.getByText('Leaf')).toBeVisible()
    expect(group.getByText('Blocked')).toBeVisible()
    expect(group.getByRole('heading')).toHaveTextContent(/7.*9/)
    expect(group.getByRole('heading')).toHaveTextContent('5 days overdue')
    expect(within(screen.getByRole('region', { name: 'No milestone' })).getByText('Alone')).toBeVisible()
    await user.keyboard('{ArrowRight} ')
    expect(button('Iterations')).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('group', { name: 'State' })).toBeVisible()
    const round = within(screen.getByRole('region', { name: 'Round one' }))
    expect(round.getByText('Leaf')).toBeVisible()
    expect(round.getByRole('heading')).toHaveTextContent('6 days left')
    expect(round.getByRole('heading')).not.toHaveTextContent(/7.*9/)
    await user.click(round.getByRole('button', { name: /Leaf/ }))
    expect(screen.getByRole('heading', { name: 'Leaf' })).toBeVisible()
  })

  it('draws no switch when the runtime does not say, and leaves the view when the source disappears', async () => {
    const user = userEvent.setup()
    const { again } = show(oneTeam, 'top', given)
    await user.click(button('Milestones'))
    again({ ...answer, teams: [team({})] })
    expect(views()).not.toHaveTextContent(/Milestones|Iterations/)
    expect(button('Tree')).toHaveAttribute('aria-pressed', 'true')
  })

  it('distinguishes a reported empty list from a team that did not say', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    const other = team({ team: 'web', withoutEpic: [ticket('Not reported')] })
    show(chart, 'top', { ...answer, teams: [team({ milestones: [] }), other] })
    await user.click(button('Milestones'))
    const none = within(screen.getByRole('region', { name: 'No milestone' }))
    expect(none.getByText('Alone')).toBeVisible()
    expect(none.queryByText('Not reported')).toBeNull()
    expect(views()).not.toHaveTextContent('Iterations')
  })

  it.each([
    ['en', 'Milestones', 'List', 'No tasks', omittedInEnglish],
    ['en', 'Iterations', 'List', 'No tasks', omittedInEnglish],
    ['ja', 'マイルストーン', '一覧', 'タスクはありません', 'Unit webのタスクは、マイルストーンとイテレーションの情報がないため、ここには出ていません。'],
  ] as const)('explains why the view omits ungrouped tasks in %s, under %s', async (locale, view, list, empty, message) => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    const reporting = team({ milestones: [], iterations: [], withoutEpic: [] })
    const other = team({ team: 'web', withoutEpic: [ticket('web#13', { title: 'An ungrouped task' })] })
    show(chart, 'top', { ...answer, teams: [reporting, other] }, locale)
    expect(screen.getByText('An ungrouped task')).toBeVisible()
    await user.click(button(view))
    expect(screen.queryByText(empty, { exact: true })).not.toBeInTheDocument()
    expect(screen.getByText(message)).toBeVisible()
    await user.click(button(list))
    expect(screen.getByText('An ungrouped task')).toBeVisible()
  })

  it('uses the tracker’s names in Japanese', () => {
    show(oneTeam, 'top', { ...answer, teams: [{ ...board, tracker: 'jira' }] }, 'ja')
    expect(button('バージョン')).toBeVisible()
    expect(button('スプリント')).toBeVisible()
  })

  it('can clear a state that only matches a team without a list, and offers no other state of that team', async () => {
    const user = userEvent.setup()
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    const other = team({ team: 'web', withoutEpic: [ticket('Hidden', { status: 'done' }), ticket('Later', { status: 'backlog' })] })
    show(chart, 'top', { ...answer, teams: [board, other] })
    await user.click(button('Tree'))
    await user.click(button('Done'))
    await user.click(button('Milestones'))
    expect(screen.getByText('No task matches the filters.')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Backlog' })).toBeNull()
    await user.click(button('Remove the filters'))
    expect(screen.getByText('Leaf')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Done' })).toBeNull()
  })
})
