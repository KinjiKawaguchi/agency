import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { readTickets, type ShownTicket, type TeamTickets } from '@/api/ticketsAnswers'
import { itemsOf, levelOf, shortTitle, taskKeyOf } from './items'

const answer = readTickets(sample)

describe('the tasks and the projects of the teams', () => {
  const { tasks, projects } = itemsOf(answer.teams)

  it('are the children of each project, then the tickets in no project, and the projects, in the order the nodes gave', () => {
    expect(tasks.map(({ key }) => key)).toEqual(['app/app#12', 'app/app#13', 'app/site#7', 'app/app#20', 'app/app#21'])
    expect(projects.map(({ key }) => key)).toEqual(['app/app#10'])
  })

  it('say of a task in a project the project’s short title, and of one in none nothing', () => {
    expect(tasks[0]?.project).toEqual({ key: 'app/app#10', title: 'Sign in with a passkey' })
    expect(tasks[3]?.project).toBeUndefined()
  })

  it('keep the same reference of two teams apart', () => {
    const twin = (team: string): TeamTickets => ({ org: 'acme', team, generatedAt: '2026-11-24T12:00:00Z', epics: [], withoutEpic: [{ ref: 'x#1', title: 'x', status: 'next', pullRequests: [] }] })
    expect(itemsOf([twin('a'), twin('b')]).tasks.map(({ key }) => key)).toEqual(['a/x#1', 'b/x#1'])
  })
})

describe('an item that several teams of a unit list', () => {
  const shown = (ref: string, extra: Partial<ShownTicket> = {}): ShownTicket => ({ ref, title: `Title of ${ref}`, status: 'next', pullRequests: [], ...extra })
  // The unit's own team reads the whole board; the team under it reads its own projects of the same board again, each with places of its own.
  const whole: TeamTickets = {
    org: 'acme', team: 'dev', generatedAt: '2026-11-24T12:00:00Z', createWith: 'dev-new',
    epics: [
      { ...shown('app#1'), children: [shown('app#2'), shown('app#3', { status: 'done' })], createWith: 'dev-under-1' },
      { ...shown('app#4'), children: [shown('app#5')] },
    ],
    withoutEpic: [shown('app#6')],
  }
  const own: TeamTickets = {
    org: 'acme', team: 'mobile', generatedAt: '2026-11-24T12:00:01Z',
    epics: [{ ...shown('app#1'), children: [shown('app#2'), shown('app#3', { status: 'done' }), shown('app#7')], createWith: 'mobile-under-1' }],
    withoutEpic: [shown('app#6'), shown('app#8')],
  }
  it('is one row that names every team that lists it, keyed and drawn as the first team gave it', () => {
    const { tasks, projects } = itemsOf([whole, own], 'merged')
    expect(projects.map(({ key, teams }) => [key, teams])).toEqual([['dev/app#1', ['dev', 'mobile']], ['dev/app#4', ['dev']]])
    expect(tasks.map(({ key, teams }) => [key, teams])).toEqual([
      ['dev/app#2', ['dev', 'mobile']], ['dev/app#3', ['dev', 'mobile']], ['dev/app#5', ['dev']], ['dev/app#6', ['dev', 'mobile']], ['mobile/app#7', ['mobile']], ['mobile/app#8', ['mobile']],
    ])
    expect(tasks.find(({ key }) => key === 'mobile/app#7')?.project).toEqual({ key: 'dev/app#1', title: 'Title of app#1' })
  })

  it('keeps what each team answered for a project, so that each team’s place for a new ticket can be told', () => {
    const [project] = itemsOf([whole, own], 'merged').projects
    expect(project?.listings.map(({ team, epic }) => [team, epic.createWith])).toEqual([['dev', 'dev-under-1'], ['mobile', 'mobile-under-1']])
  })

  it('is one item whichever team and node answered: an equal reference names one item of the org', () => {
    const { tasks, projects } = itemsOf([whole, own], 'merged')
    expect(projects.map(({ key }) => key)).toEqual(['dev/app#1', 'dev/app#4'])
    expect(tasks.filter(({ ticket }) => ticket.ref === 'app#2').map(({ key, teams }) => [key, teams])).toEqual([['dev/app#2', ['dev', 'mobile']]])
  })

  it('is a row for each team that lists it on the person page, where a name is a team’s', () => {
    for (const { tasks, projects } of [itemsOf([whole, own], 'perTeam'), itemsOf([whole, own])]) {
      expect(projects.map(({ key }) => key)).toEqual(['dev/app#1', 'dev/app#4', 'mobile/app#1'])
      expect(tasks.filter(({ ticket }) => ticket.ref === 'app#2').map(({ key, teams }) => [key, teams])).toEqual([['dev/app#2', ['dev']], ['mobile/app#2', ['mobile']]])
    }
  })

  it('opens from the key of any team that lists it, as an address names it', () => {
    const { tasks } = itemsOf([whole, own], 'merged')
    expect(taskKeyOf(tasks, 'mobile/app#2')).toBe('dev/app#2')
    expect(taskKeyOf(tasks, 'dev/app#2')).toBe('dev/app#2')
    expect(taskKeyOf(tasks, 'mobile/app#7')).toBe('mobile/app#7')
    expect(taskKeyOf(tasks, 'mobile/app#99')).toBe('mobile/app#99')
  })
})

describe('a project’s short title', () => {
  it('drops "Epic: " and a conventional commit’s "feat(x): ", and nothing else', () => {
    expect(shortTitle('Epic: Sign in with a passkey')).toBe('Sign in with a passkey')
    expect(shortTitle('feat(web): ask for a passkey')).toBe('ask for a passkey')
    expect(shortTitle('Epic: feat(web)!: ask')).toBe('ask')
    expect(shortTitle('fix: the date')).toBe('the date')
    expect(shortTitle('Plan: the year')).toBe('Plan: the year')
    expect(shortTitle('Notes on feat: a title')).toBe('Notes on feat: a title')
    expect(shortTitle('Sign in')).toBe('Sign in')
  })
})

describe('the priority a task is ordered by', () => {
  it('is 4 for the highest down to 1 for low, and 0 or less for deferred, none and a word this page does not know', () => {
    expect(['highest', 'high', 'medium', 'low', 'deferred', 'unknown', undefined].map((priority) => levelOf(priority as never))).toEqual([4, 3, 2, 1, 0, -1, -1])
  })
})
