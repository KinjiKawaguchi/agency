import type { OrgTicketsAnswer, ShownStatus, ShownTicket } from '../../api/ticketsAnswers'
import { heldBy } from './heldBy'

const ticket = (ref: string, status: ShownStatus, assignee: string | undefined, title = `Task ${ref}`): ShownTicket => ({ ref, title, status, ...(assignee === undefined ? {} : { assignee }), pullRequests: [] })
const epic = (ref: string, children: readonly ShownTicket[]) => ({ ...ticket(ref, 'inProgress', undefined, `Epic: Project ${ref}`), children, createWith: '', prioritizeWith: '' }) as unknown as OrgTicketsAnswer['teams'][number]['epics'][number]
const team = (id: string, epics: OrgTicketsAnswer['teams'][number]['epics'], withoutEpic: readonly ShownTicket[]): OrgTicketsAnswer['teams'][number] => ({ org: 'acme', team: id, generatedAt: '2026-12-01T00:00:00Z', epics, withoutEpic })
const answer = (...teams: OrgTicketsAnswer['teams'][number][]): OrgTicketsAnswer => ({ org: 'acme', generatedAt: '2026-12-01T00:00:00Z', teams, unavailable: [] })
const names = (entries: Record<string, string>) => new Map(Object.entries(entries))

describe('the tasks a member holds', () => {
  const app = team('app', [epic('app#1', [ticket('app#2', 'next', 'lead'), ticket('app#3', 'inProgress', 'lead'), ticket('app#4', 'done', 'lead'), ticket('app#5', 'inProgress', 'other')])], [ticket('app#6', 'release', 'lead'), ticket('app#7', 'backlog', 'lead'), ticket('app#8', 'backlog', 'lead')])

  it('lists the tasks in progress, waiting for release and next by project, the project’s first and the tasks of no project last, each project by state', () => {
    const held = heldBy(answer(app), names({ 'acme/app': 'lead' }))
    expect(held.groups.map((group) => [group.project?.title, group.tasks.map(({ ticket: one }) => one.ref)])).toEqual([['Project app#1', ['app#3', 'app#2']], [undefined, ['app#6']]])
  })

  it('counts the backlog and leaves out what is done and what another member holds', () => {
    const held = heldBy(answer(app), names({ 'acme/app': 'lead' }))
    expect(held.backlog).toEqual([{ team: 'app', name: 'lead', count: 2 }])
    expect(held.groups.flatMap((group) => group.tasks.map(({ ticket: one }) => one.ref))).not.toContain('app#4')
    expect(held.groups.flatMap((group) => group.tasks.map(({ ticket: one }) => one.ref))).not.toContain('app#5')
  })

  it('takes a task as theirs by the name their team gives them, so that the same name in a team that does not name them is not theirs', () => {
    const web = team('web', [], [ticket('web#1', 'next', 'lead')])
    const held = heldBy(answer(app, web), names({ 'acme/app': 'lead' }))
    expect(held.groups.flatMap((group) => group.tasks.map(({ ticket: one }) => one.ref))).not.toContain('web#1')
    expect(heldBy(answer(app, web), names({ 'acme/app': 'lead', 'acme/web': 'lead' })).groups.flatMap((group) => group.tasks.map(({ ticket: one }) => one.ref))).toContain('web#1')
  })

  it('counts the backlog by team, each with the name that team gives them, which is what the tasks tab narrows to', () => {
    const web = team('web', [], [ticket('web#1', 'backlog', 'chief'), ticket('web#2', 'backlog', 'chief'), ticket('web#3', 'backlog', 'chief'), ticket('web#4', 'backlog', 'lead')])
    const held = heldBy(answer(app, web), names({ 'acme/app': 'lead', 'acme/web': 'chief' }))
    expect(held.backlog).toEqual([{ team: 'app', name: 'lead', count: 2 }, { team: 'web', name: 'chief', count: 3 }])
  })

  it('names the team they are named in that the answer does not give, which is not the same as holding none', () => {
    const held = heldBy(answer(app), names({ 'acme/app': 'lead', 'acme/web': 'chief' }))
    expect(held.unread).toEqual(['web'])
    expect(heldBy(answer(app), names({ 'acme/app': 'lead' })).unread).toEqual([])
  })
})
