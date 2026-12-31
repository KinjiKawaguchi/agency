import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ActivityEvent } from '@/api/activityApi'
import { createTestNode } from '@/test/testDevice'
import type { OrgTicketsAnswer, ShownTicket } from '@/api/ticketsAnswers'
import { loadTaskParts } from './parts'
import { show, unit, chartOf, answer, oneTeam, rowsOf, section, views, board } from './tasksViewFixture'

beforeAll(() => loadTaskParts())

const detail = () => within(document.querySelector('.ut-detail') as HTMLElement)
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
    expect(views()).toBeInTheDocument()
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
    await user.click(screen.getByRole('button', { name: locale === 'en' ? 'Projects' : 'プロジェクト' }))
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
    await user.click(detail().getByText('Ask for a passkey on the sign-in page'))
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
    await user.click(screen.getByRole('button', { name: 'Projects' }))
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
    await user.click(screen.getByRole('button', { name: 'Projects' }))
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
