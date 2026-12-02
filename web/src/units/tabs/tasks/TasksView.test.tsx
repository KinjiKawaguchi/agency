import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { OrgChart } from '../../../api/clientApi'
import { readTickets, type OrgTicketsAnswer, type ShownTicket } from '../../../api/ticketsAnswers'
import { I18nProvider } from '../../../i18n'
import { PAGE } from './taskModel'
import { TasksView } from './TasksView'

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
const answer = readTickets(sample)

function show(chart: OrgChart, unitId: string, given: OrgTicketsAnswer = answer, locale: 'en' | 'ja' = 'en') {
  window.localStorage.clear()
  return render(
    <I18nProvider initial={locale}>
      <TasksView chart={chart} unit={unitId} answer={given} />
    </I18nProvider>,
  )
}

const oneTeam = chartOf(unit('top'), unit('app', 'top', true))
const rowsOf = (group: HTMLElement) => within(group).getAllByRole('button').filter((button) => button.classList.contains('ut-row'))
const section = (name: string) => screen.getByRole('region', { name })

describe('the tasks of a unit', () => {
  it('are in groups by state, in the order of the tab, with the count of each and the finished ones folded', () => {
    show(oneTeam, 'top')
    const heads = screen.getAllByRole('button', { expanded: undefined }).filter((button) => button.classList.contains('ut-group-head'))
    expect(heads.map((head) => head.textContent)).toEqual(['▾In progress, 1', '▾Next, 1', '▾Backlog, 2', '▸Done, 1'])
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

  it('mark the row that is chosen, and only one', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    const [first] = rowsOf(section('Tasks that are in progress'))
    const [second] = rowsOf(section('Tasks that are next'))
    await user.click(first as HTMLElement)
    expect(first).toHaveAttribute('aria-current', 'true')
    await user.click(second as HTMLElement)
    expect(first).not.toHaveAttribute('aria-current')
    expect(second).toHaveAttribute('aria-current', 'true')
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

  it('is not named where one team has them, and the unit of one team shows that team’s tasks only', () => {
    show(chart, 'web', twoTeams())
    expect(screen.getByText('A web task')).toBeInTheDocument()
    expect(screen.queryByText('Team Unit web')).not.toBeInTheDocument()
    expect(screen.queryByText('Ask for a passkey on the sign-in page')).not.toBeInTheDocument()
  })
})

describe('the filters', () => {
  it('narrow the list by priority, by assignee and by project, and "remove the filters" shows everything again', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.selectOptions(screen.getByLabelText('Priority'), 'deferred')
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
    expect(screen.queryByText('Fix the date on the invoice page')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove the filters' }))
    expect(screen.getByText('Fix the date on the invoice page')).toBeInTheDocument()
    await user.selectOptions(screen.getByLabelText('Assignee'), 'bob')
    expect(screen.getByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.queryByText('Try a dark theme')).not.toBeInTheDocument()
    await user.selectOptions(screen.getByLabelText('Assignee'), 'all')
    await user.selectOptions(screen.getByLabelText('Project'), 'none')
    expect(screen.queryByText('Ask for a passkey on the sign-in page')).not.toBeInTheDocument()
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
  })

  it('say that nothing matches, with the way to remove the filters, and not that the unit has no tasks', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.selectOptions(screen.getByLabelText('Priority'), 'highest')
    expect(screen.getByText('No task matches the filters.')).toBeInTheDocument()
    expect(screen.queryByText('This unit has no tasks')).not.toBeInTheDocument()
    await user.click(screen.getAllByRole('button', { name: 'Remove the filters' })[0] as HTMLElement)
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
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
    expect(screen.getByText('This unit has no tasks')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('says that a unit has no team, in the owner’s sentence, and does not call it an empty board', () => {
    show(chartOf(unit('top'), unit('lone')), 'lone')
    expect(screen.getByText('This unit has no team')).toBeInTheDocument()
    expect(screen.queryByText('This unit has no tasks')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('names a team that did not answer, with the reason, and does not call its unit empty', () => {
    const given = { ...answer, teams: [], unavailable: [{ team: 'app', reason: 'the team’s node did not answer' }] }
    show(oneTeam, 'top', given)
    expect(screen.getByText('These teams’ tasks are not here:')).toBeInTheDocument()
    expect(screen.getByText('Unit app: the team’s node did not answer')).toBeInTheDocument()
    expect(screen.queryByText('This unit has no tasks')).not.toBeInTheDocument()
  })

  it('names a team that the answer names neither way as missing, with a sentence of its own, and never as an empty unit', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [] })
    expect(screen.getByText('These teams’ tasks are not here:')).toBeInTheDocument()
    expect(screen.getByText('Unit app: The node’s answer did not include this team.')).toBeInTheDocument()
    expect(screen.queryByText('This unit has no tasks')).not.toBeInTheDocument()
    expect(screen.queryByText('This unit has no team')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Tasks/ })).not.toBeInTheDocument()
  })

  it('names the team that did not answer above the tasks of the one that did', () => {
    const chart = chartOf(unit('top'), unit('app', 'top', true), unit('web', 'top', true))
    show(chart, 'top', { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer' }] })
    expect(screen.getByText('Unit web: the team’s node did not answer')).toBeInTheDocument()
    expect(screen.getByText('Try a dark theme')).toBeInTheDocument()
  })
})

describe('in Japanese', () => {
  it('says the states, the priorities and the switch with the owner’s words', () => {
    show(oneTeam, 'top', answer, 'ja')
    expect(screen.getByRole('button', { name: 'タスク 4' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'プロジェクト 1' })).toBeInTheDocument()
    const heads = screen.getAllByRole('button').filter((button) => button.classList.contains('ut-group-head')).map((button) => button.textContent)
    expect(heads).toEqual(['▾作業中、1', '▾次にやる、1', '▾バックログ、2', '▸完了、1'])
    expect(screen.getAllByRole('img', { name: '優先度 高' }).length).toBeGreaterThan(0)
    expect(screen.getAllByText('担当なし', { selector: '.ut-tag' }).length).toBeGreaterThan(0)
  })

  it('says that a unit has no tasks in the owner’s sentence', () => {
    show(oneTeam, 'top', { ...answer, teams: [{ ...(answer.teams[0] as OrgTicketsAnswer['teams'][number]), epics: [], withoutEpic: [] }] }, 'ja')
    expect(screen.getByText('この単位には、タスクがありません')).toBeInTheDocument()
    expect(screen.getByText('チームのボードにタスクができると、ここに並びます。')).toBeInTheDocument()
  })

  it('says that a team is missing, and that no team runs a unit', () => {
    show(oneTeam, 'top', { ...answer, teams: [], unavailable: [] }, 'ja')
    expect(screen.getByText('次のチームのタスクはここにありません:')).toBeInTheDocument()
    expect(screen.getByText('Unit app: ノードの答えに、このチームがありませんでした')).toBeInTheDocument()
    show(chartOf(unit('lone')), 'lone', answer, 'ja')
    expect(screen.getByText('この単位には、チームがありません')).toBeInTheDocument()
    expect(screen.getByText('チームができると、そのボードのタスクが、ここに並びます。')).toBeInTheDocument()
  })
})
