import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { readTickets, type ShownTicket, type TeamTickets } from '@/api/ticketsAnswers'
import { assigneesOf, BOARD_MOST, BOARD_STATES, columnsOf, creatableOf, groupsOf, tasksOfProject, NO_FILTERS, openCount, pageOf, PAGE, isFinished, projectRows, projectsMatching, STATE_ORDER, tasksMatching } from './taskModel'
import { itemsOf, keyOf, type Task } from '@/entities/task'

const answer = readTickets(sample)
const ticket = (ref: string, extra: Partial<ShownTicket> = {}): Task => ({ key: keyOf('app', ref), team: 'app', teams: ['app'], ticket: { ref, title: ref, status: 'next', pullRequests: [], ...extra } })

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

  it('is counted once by the tab: the open tasks, the tasks of a project, and the projects', () => {
    const { tasks, projects } = itemsOf([whole, own], 'merged')
    expect(openCount(tasks)).toBe(5)
    expect(tasksOfProject(tasks, 'dev/app#1').map(({ key }) => key)).toEqual(['dev/app#2', 'dev/app#3', 'mobile/app#7'])
    expect(projectRows(projects)).toHaveLength(2)
  })

  it('has the places of each team for a new ticket', () => {
    const places = creatableOf([whole, own], 'merged').flatMap(({ team, places: each }) => each.map(({ place, project: under }) => [team, place, under?.key]))
    expect(places).toEqual([['dev', 'dev-new', undefined], ['dev', 'dev-under-1', 'dev/app#1'], ['mobile', 'mobile-under-1', 'dev/app#1']])
  })
})

describe('the groups by state', () => {
  const tasks = [
    ticket('a', { status: 'done', effectivePriority: 'highest' }),
    ticket('b', { status: 'backlog', effectivePriority: 'low' }),
    ticket('c', { status: 'inProgress' }),
    ticket('d', { status: 'release', effectivePriority: 'medium' }),
    ticket('e', { status: 'inProgress', effectivePriority: 'highest' }),
    ticket('f', { status: 'inProgress', effectivePriority: 'highest' }),
    ticket('g', { status: 'inProgress', effectivePriority: 'high' }),
    ticket('h', { status: 'unknown' }),
    ticket('i', { status: 'next' }),
  ]

  it('come in the order the tab lists them, with no empty group, the finished ones last', () => {
    expect(groupsOf(tasks).map((group) => group.state)).toEqual(['inProgress', 'release', 'next', 'backlog', 'done', 'unknown'])
    expect(STATE_ORDER[0]).toBe('inProgress')
    expect(groupsOf([ticket('x', { status: 'next' })]).map((group) => group.state)).toEqual(['next'])
  })

  it('hold the highest priority first and the order the node gave inside one priority', () => {
    const working = groupsOf(tasks)[0]
    expect(working?.tasks.map(({ ticket: one }) => one.ref)).toEqual(['e', 'f', 'g', 'c'])
  })
})

describe('the filters', () => {
  const { tasks, projects } = itemsOf(answer.teams)

  it('keep every task when none is set', () => {
    expect(tasksMatching(tasks, NO_FILTERS)).toEqual(tasks)
    expect(projectsMatching(projects, NO_FILTERS)).toEqual(projects)
  })

  it('keep the tasks of one priority, a word this page does not know counting as none', () => {
    expect(tasksMatching(tasks, { ...NO_FILTERS, priority: 'high' }).map(({ ticket: one }) => one.ref)).toEqual(['app#12', 'app#13'])
    expect(tasksMatching(tasks, { ...NO_FILTERS, priority: 'none' }).map(({ ticket: one }) => one.ref)).toEqual(['app#20'])
    expect(tasksMatching([ticket('u', { effectivePriority: 'unknown' })], { ...NO_FILTERS, priority: 'none' })).toHaveLength(1)
    expect(tasksMatching(tasks, { ...NO_FILTERS, priority: 'deferred' }).map(({ ticket: one }) => one.ref)).toEqual(['app#21'])
  })

  it('keep the tasks of one assignee, or of nobody', () => {
    expect(tasksMatching(tasks, { ...NO_FILTERS, assignee: 'bob' }).map(({ ticket: one }) => one.ref)).toEqual(['app#13'])
    expect(tasksMatching(tasks, { ...NO_FILTERS, assignee: 'none' }).map(({ ticket: one }) => one.ref)).toEqual(['site#7', 'app#20', 'app#21'])
  })

  it('keep the tasks of one project, or those in none', () => {
    expect(tasksMatching(tasks, { ...NO_FILTERS, project: 'app/app#10' })).toHaveLength(3)
    expect(tasksMatching(tasks, { ...NO_FILTERS, project: 'none' }).map(({ ticket: one }) => one.ref)).toEqual(['app#20', 'app#21'])
    expect(projectsMatching(projects, { ...NO_FILTERS, project: 'app/app#10' })).toEqual(projects)
    expect(projectsMatching(projects, { ...NO_FILTERS, project: 'app/other' })).toEqual([])
  })

  it('narrow by all three together', () => {
    expect(tasksMatching(tasks, { priority: 'high', assignee: 'bob', project: 'app/app#10' }).map(({ ticket: one }) => one.ref)).toEqual(['app#13'])
    expect(tasksMatching(tasks, { priority: 'high', assignee: 'bob', project: 'none' })).toEqual([])
  })

  it('narrow the projects by priority and assignee', () => {
    expect(projectsMatching(projects, { ...NO_FILTERS, priority: 'high', assignee: 'lead' })).toEqual(projects)
    expect(projectsMatching(projects, { ...NO_FILTERS, priority: 'low' })).toEqual([])
    expect(projectsMatching(projects, { ...NO_FILTERS, assignee: 'none' })).toEqual([])
  })

  it('list the people who hold something, once each, in the order they first appear', () => {
    expect(assigneesOf(tasks.map(({ ticket: one }) => one))).toEqual(['alice', 'bob'])
  })
})

describe('the count of open tasks', () => {
  it('is the tasks that are not done, a state this page does not know included', () => {
    expect(openCount([ticket('a', { status: 'done' }), ticket('b', { status: 'unknown' }), ticket('c')])).toBe(2)
  })
})

describe('the pages of a group', () => {
  it(`show ${PAGE} rows, then say how many more come: the rest, at most ${PAGE}`, () => {
    expect(pageOf(120, PAGE)).toEqual({ visible: 50, rest: 70, next: 50 })
    expect(pageOf(120, 2 * PAGE)).toEqual({ visible: 100, rest: 20, next: 20 })
    expect(pageOf(120, 3 * PAGE)).toEqual({ visible: 120, rest: 0, next: 0 })
    expect(pageOf(3, PAGE)).toEqual({ visible: 3, rest: 0, next: 0 })
    expect(pageOf(0, PAGE)).toEqual({ visible: 0, rest: 0, next: 0 })
  })
})

describe('the rows of the projects', () => {
  it('are by state in the order of the tab, then by priority, highest first', () => {
    const epic = (ref: string, status: ShownTicket['status'], effectivePriority?: ShownTicket['effectivePriority']) => {
      const shown = { ref, title: ref, status, pullRequests: [], children: [], ...(effectivePriority === undefined ? {} : { effectivePriority }) }
      return { key: ref, team: 'app', teams: ['app'], epic: shown, listings: [{ team: 'app', epic: shown }] }
    }
    const rows = projectRows([epic('a', 'done', 'highest'), epic('b', 'next'), epic('c', 'inProgress', 'low'), epic('d', 'inProgress', 'high'), epic('e', 'next')])
    expect(rows.map(({ key }) => key)).toEqual(['d', 'c', 'b', 'e', 'a'])
  })


  describe('a project whose tasks are all done', () => {
    const task = (ref: string, status: ShownTicket['status']): ShownTicket => ({ ref, title: ref, status, pullRequests: [] })
    const project = (key: string, statuses: ShownTicket['status'][]) => {
      const shown = { ref: key, title: key, status: 'inProgress' as const, pullRequests: [], children: statuses.map((status, index) => task(`${key}-${index}`, status)) }
      return { key, team: 'app', teams: ['app'], epic: shown, listings: [{ team: 'app', epic: shown }] }
    }
    const all = [project('none', []), project('some', ['done', 'next']), project('one', ['done']), project('many', ['done', 'done', 'done']), project('open', ['next', 'inProgress'])]

    it('is in no list: n of n done, for any n above 0', () => {
      expect(projectRows(all).map(({ key }) => key)).toEqual(['none', 'some', 'open'])
    })

    it('is told apart from one with no task and from one with a task left', () => {
      expect(all.map(isFinished)).toEqual([false, false, true, true, false])
    })
  })
})

describe('the columns of the board', () => {
  const tasks = [
    ticket('a', { status: 'done' }),
    ticket('b', { status: 'backlog', effectivePriority: 'low' }),
    ticket('c', { status: 'inProgress' }),
    ticket('d', { status: 'inProgress', effectivePriority: 'highest' }),
    ticket('h', { status: 'unknown' }),
  ]

  it('are one for each state from what is being worked on to what waits, an empty one too, the highest priority first, and the finished ones left out', () => {
    const columns = columnsOf(tasks.slice(0, 4), false)
    expect(columns.map((column) => column.state)).toEqual([...BOARD_STATES])
    expect(columns.map((column) => column.tasks.map(({ ticket: one }) => one.ref))).toEqual([['d', 'c'], [], [], ['b']])
  })

  it('add the finished ones after them when they are asked for', () => {
    expect(columnsOf(tasks.slice(0, 4), true).map((column) => column.state)).toEqual(['inProgress', 'release', 'next', 'backlog', 'done'])
    expect(columnsOf(tasks.slice(0, 4), true).at(-1)?.tasks.map(({ ticket: one }) => one.ref)).toEqual(['a'])
  })

  it('have a column for a state this page does not know only when a task is in it', () => {
    expect(columnsOf(tasks.slice(0, 4), false).some((column) => column.state === 'unknown')).toBe(false)
    expect(columnsOf(tasks, false).at(-1)).toMatchObject({ state: 'unknown' })
    expect(columnsOf(tasks, false).at(-1)?.tasks).toHaveLength(1)
  })

  it(`show ${BOARD_MOST} items at most in one column`, () => {
    expect(BOARD_MOST).toBe(40)
  })
})

describe('the tasks of a project', () => {
  it('are those whose project it is, in the order the nodes gave', () => {
    const inProject = (ref: string, key: string): Task => ({ ...ticket(ref), project: { key, title: key } })
    const tasks = [inProject('a', 'app/p1'), inProject('b', 'app/p2'), ticket('c'), inProject('d', 'app/p1')]
    expect(tasksOfProject(tasks, 'app/p1').map(({ ticket: one }) => one.ref)).toEqual(['a', 'd'])
    expect(tasksOfProject(tasks, 'app/p3')).toEqual([])
  })
})

describe('where a ticket can be made', () => {
  const team = (extra: Partial<TeamTickets>): TeamTickets => ({ org: 'acme', team: 'app', generatedAt: '2026-11-24T12:00:00Z', epics: [], withoutEpic: [], ...extra })
  const epic = (ref: string, createWith?: string): TeamTickets['epics'][number] => ({ ref, title: `Epic: ${ref}`, status: 'next', pullRequests: [], children: [], ...(createWith === undefined ? {} : { createWith }) })

  it('is the team’s own place and each project that gave one, never one that was made up', () => {
    const creatable = creatableOf([team({ createWith: 'app', epics: [epic('app#10', 'app#10'), epic('app#11')] })])
    expect(creatable).toEqual([{ team: 'app', places: [{ place: 'app' }, { place: 'app#10', project: { key: 'app/app#10', title: 'app#10' } }] }])
  })

  it('is a project’s place alone for a team that gave none for a ticket in no project, and nothing for a team that gave none', () => {
    expect(creatableOf([team({ epics: [epic('app#10', 'app#10')] })])).toEqual([{ team: 'app', places: [{ place: 'app#10', project: { key: 'app/app#10', title: 'app#10' } }] }])
    expect(creatableOf([team({ epics: [epic('app#10')] }), team({ team: 'web' })])).toEqual([])
  })

  it('keeps the teams in the order of the unit', () => {
    expect(creatableOf([team({ team: 'a', createWith: 'a' }), team({ team: 'b' }), team({ team: 'c', createWith: 'c' })]).map((one) => one.team)).toEqual(['a', 'c'])
  })
})
