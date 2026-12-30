import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { OrgTicketsAnswer, ShownTicket } from '@/api/ticketsAnswers'
import { PAGE } from './taskModel'
import { loadTaskParts } from './parts'
import { show, unit, chartOf, answer, oneTeam, section, headsOf, finishedAnswer, board } from './tasksViewFixture'

beforeAll(() => loadTaskParts())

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
    await user.click(screen.getByRole('button', { name: 'Projects' }))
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
  it('show the priority, lead and completion ring in the group and the state in the project details', async () => {
    const user = userEvent.setup()
    show(oneTeam, 'top')
    await user.click(screen.getByRole('button', { name: 'Projects' }))
    const heading = screen.getByRole('button', { name: /Sign in with a passkey/ })
    const row = within(heading)
    expect(row.getByRole('img', { name: 'Priority High' })).toBeInTheDocument()
    expect(row.getByText('lead')).toBeInTheDocument()
    const ring = within(heading.parentElement!).getByRole('img', { name: '1 of 3' })
    expect(ring).toHaveTextContent('1/3')
    expect(ring.querySelectorAll('circle')).toHaveLength(2)
    await user.click(heading)
    const detail = await screen.findByRole('region', { name: 'Sign in with a passkey' })
    const state = await within(detail).findByText('State', { selector: 'dt' })
    expect(state.nextElementSibling).toHaveTextContent('In progress')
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
  it('says the states, the priorities and the views with the owner’s words', () => {
    show(oneTeam, 'top', answer, 'ja')
    expect(within(screen.getByRole('group', { name: '表示' })).getAllByRole('button').map((button) => button.textContent)).toEqual(['ツリー', 'ボード', 'プロジェクト', 'マイルストーン', 'イテレーション', '一覧'])
    expect(headsOf()).toEqual(['作業中、1', '次にやる、1', 'バックログ、2', '完了、1'])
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
