import sample from '../../../testdata/client/tickets.json' with { type: 'json' }
import teamSample from '../../../testdata/tickets.sample.json' with { type: 'json' }
import { readTickets } from './ticketsAnswers'
import { MalformedAnswer } from './malformedAnswer'

const dirty = (text: string): string => text.replaceAll('X', String.fromCodePoint(0x202e))

/** The node's answer with one team, the shared sample, changed by `edit`. */
const answerWith = (edit: (team: Record<string, unknown>) => void): unknown => {
  const team = structuredClone(teamSample) as Record<string, unknown>
  edit(team)
  return { org: 'acme', generatedAt: '2026-11-24T12:00:00Z', teams: [team], unavailable: [] }
}

const firstLoose = (answer: ReturnType<typeof readTickets>) => answer.teams[0]?.withoutEpic[0]

const readTeam = (fields: Record<string, unknown>) =>
  readTickets({ ...sample, teams: [{ ...teamSample, ...fields }] }).teams[0]

describe('reading the tickets answer', () => {
  it('reads the node’s own answer as it is', () => {
    expect(readTickets(sample)).toEqual(sample)
  })

  it('reads a priority or a status it does not know as unknown, and keeps the rest of the answer', () => {
    const answer = readTickets(
      answerWith((team) => {
        const loose = team.withoutEpic as Array<Record<string, unknown>>
        loose[0] = { ...loose[0], priority: 'urgent', effectivePriority: 'urgent', status: 'parked' }
      }),
    )
    expect(firstLoose(answer)).toMatchObject({ priority: 'unknown', effectivePriority: 'unknown', status: 'unknown' })
    expect(answer.teams[0]?.epics[0]?.children).toHaveLength(3)
  })

  it('reads a reason for a block that it does not know as unknown, and leaves out a service it does not know', () => {
    const team = readTeam({
      tracker: 'paper',
      withoutEpic: [{ ...teamSample.withoutEpic[0], blocked: { reason: 'weather', since: '2026-11-20' } }],
    })
    expect(team?.withoutEpic[0]?.blocked).toEqual({ reason: 'unknown', since: '2026-11-20' })
    expect(team).not.toHaveProperty('tracker')
  })

  it('keeps apart a team that names no milestone and one that does not say', () => {
    const silent = readTeam({ milestones: undefined, iterations: undefined })
    expect(silent).not.toHaveProperty('milestones')
    expect(silent).not.toHaveProperty('iterations')
    const empty = readTeam({ milestones: [], iterations: [] })
    expect(empty).toMatchObject({ milestones: [], iterations: [] })
  })

  it('makes the title of a milestone and of an iteration printable', () => {
    const team = readTeam({
      milestones: [{ id: 'm', title: dirty('OneX') }],
      iterations: [{ id: 'i', title: dirty('XTwo'), start: '2026-11-16', end: '2026-11-29' }],
    })
    expect(team).toMatchObject({ milestones: [{ title: 'One?' }], iterations: [{ title: '?Two' }] })
  })

  it.each([
    ['a nonexistent day', { milestones: [{ id: 'm', title: 'One', due: '2026-02-31' }] }],
    ['an iteration without its last day', { iterations: [{ id: 'i', title: 'One', start: '2026-11-16' }] }],
    ['an iteration ending before its start', { iterations: [{ id: 'i', title: 'One', start: '2026-11-16', end: '2026-11-15' }] }],
    ['a negative count', { milestones: [{ id: 'm', title: 'One', tasks: { total: 3, done: -1 } }] }],
    ['more tasks done than listed in the total', { milestones: [{ id: 'm', title: 'One', tasks: { total: 3, done: 4 } }] }],
  ])('does not take %s', (_, given) => {
    expect(() => readTeam(given)).toThrow(MalformedAnswer)
  })

  it('leaves a priority out when the node gave none, which is not unknown', () => {
    const answer = readTickets(sample)
    const child = answer.teams[0]?.epics[0]?.children[0]
    expect(child).not.toHaveProperty('priority')
    expect(child?.effectivePriority).toBe('high')
  })

  it('makes what people wrote printable: titles, the board’s Team, the holder, pull request titles, and the reasons', () => {
    const answer = readTickets({
      ...(answerWith((team) => {
        const loose = team.withoutEpic as Array<Record<string, unknown>>
        loose[0] = { ...loose[0], title: dirty('PayXlater'), team: dirty('XApp'), assignee: dirty('aliceX'), pullRequests: [{ repo: 'acme/app', number: 7, title: dirty('fixX') }] }
      }) as object),
      unavailable: [{ team: 'site', reason: dirty('downX') }],
    })
    expect(firstLoose(answer)).toMatchObject({ title: 'Pay?later', team: '?App', assignee: 'alice?', pullRequests: [{ title: 'fix?' }] })
    expect(answer.unavailable).toEqual([{ team: 'site', reason: 'down?' }])
  })

  it('keeps the code of the reason when the node gives one, reads a code it does not know as unknown, and leaves it out when there is none', () => {
    const answer = readTickets({
      ...(answerWith(() => undefined) as object),
      unavailable: [
        { team: 'site', reason: 'down', code: 'couldNotReach' },
        { team: 'ops', reason: 'down', code: 'tooBusy' },
        { team: 'web', reason: 'the runtime did not answer' },
        { team: 'odd', reason: 'down', code: 7 },
      ],
    })
    expect(answer.unavailable).toEqual([
      { team: 'site', reason: 'down', code: 'couldNotReach' },
      { team: 'ops', reason: 'down', code: 'unknown' },
      { team: 'web', reason: 'the runtime did not answer' },
      { team: 'odd', reason: 'down' },
    ])
  })

  it('cuts the reason a team could not report, which its node wrote, at 200 characters', () => {
    const answer = readTickets({ ...(answerWith(() => undefined) as object), unavailable: [{ team: 'site', reason: `${'because '.repeat(60)}end` }] })
    expect(answer.unavailable).toEqual([{ team: 'site', reason: `${'because '.repeat(25).trimEnd()}…` }])
  })

  it('reads an empty title as empty: the node may give one', () => {
    const answer = readTickets(answerWith((team) => void ((team.withoutEpic as Array<Record<string, unknown>>)[0]!.title = '')))
    expect(firstLoose(answer)?.title).toBe('')
  })

  it.each([
    ['no teams list', (answer: Record<string, unknown>) => void delete answer.teams],
    ['a ticket with no reference', (answer: Record<string, unknown>) => void ((answer.teams as Array<{ withoutEpic: Array<Record<string, unknown>> }>)[0]!.withoutEpic[0]!.ref = '')],
    ['an epic with no children list', (answer: Record<string, unknown>) => void delete (answer.teams as Array<{ epics: Array<Record<string, unknown>> }>)[0]!.epics[0]!.children],
    ['a pull request numbered 0', (answer: Record<string, unknown>) => void ((answer.teams as Array<{ withoutEpic: Array<Record<string, unknown>> }>)[0]!.withoutEpic[0]!.pullRequests = [{ repo: 'acme/app', number: 0, title: '' }])],
    ['points that are not a whole number', (answer: Record<string, unknown>) => void ((answer.teams as Array<{ withoutEpic: Array<Record<string, unknown>> }>)[0]!.withoutEpic[0]!.points = 1.5)],
    ['a ticket with no title', (answer: Record<string, unknown>) => void delete (answer.teams as Array<{ withoutEpic: Array<Record<string, unknown>> }>)[0]!.withoutEpic[0]!.title],
    ['a pull request with no title', (answer: Record<string, unknown>) => void ((answer.teams as Array<{ withoutEpic: Array<Record<string, unknown>> }>)[0]!.withoutEpic[0]!.pullRequests = [{ repo: 'acme/app', number: 7 }])],
    ['an unavailable team with no reason', (answer: Record<string, unknown>) => void (answer.unavailable = [{ team: 'site' }])],
  ])('refuses the whole answer with %s', (_name, edit) => {
    const answer = structuredClone(sample) as Record<string, unknown>
    edit(answer)
    expect(() => readTickets(answer)).toThrow(MalformedAnswer)
  })
})
