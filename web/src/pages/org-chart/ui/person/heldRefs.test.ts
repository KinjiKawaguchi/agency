import sampleTickets from '../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { readTickets } from '@/api/ticketsAnswers'
import { heldRefs } from './heldRefs'

const answer = readTickets({
  ...sampleTickets,
  teams: sampleTickets.teams.map((team) => ({
    ...team,
    epics: team.epics.map((epic) => ({ ...epic, children: epic.children.map((child, index) => ({ ...child, assignee: index === 0 ? 'lead' : 'other' })) })),
    withoutEpic: team.withoutEpic.map((one) => ({ ...one, assignee: 'lead' })),
  })),
})

describe('the refs a member holds', () => {
  it('are those of the tasks given the name their team uses for them, in any state, and no one else’s', () => {
    const mine = heldRefs(answer, new Map([['acme/app', 'lead']]))
    const first = answer.teams[0]
    expect(mine.has(first?.epics[0]?.children[0]?.ref ?? 'missing')).toBe(true)
    expect(mine.has(first?.epics[0]?.children[1]?.ref ?? 'missing')).toBe(false)
    expect(mine.has(first?.withoutEpic[0]?.ref ?? 'missing')).toBe(true)
  })

  it('are none for a team that does not name them, and a name is only theirs in the team that gives it', () => {
    expect(heldRefs(answer, new Map()).size).toBe(0)
    expect(heldRefs(answer, new Map([['acme/elsewhere', 'lead']])).size).toBe(0)
  })
})
