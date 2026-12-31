import { readTimelines } from '../../api/timelineAnswers'
import { sampleTeamView } from '../../api/teamview'
import { timelinesAt } from './timelines'

const now = new Date('2026-11-25T12:00:00Z')
const agents = sampleTeamView.people.filter((person) => person.kind === 'agent')

describe('the timelines of the mock node', () => {
  it('are an answer the client reads whole, one entry for each agent of the team', () => {
    const answer = timelinesAt(sampleTeamView, now)
    expect(readTimelines(answer)).toEqual(answer)
    expect(answer.agents.map((agent) => agent.name)).toEqual(agents.map((person) => person.id))
  })

  it('name only requests of the team that the agent raised', () => {
    const raisedBy = new Map(sampleTeamView.requests.map((request) => [request.id, request.from]))
    for (const agent of timelinesAt(sampleTeamView, now).agents) {
      for (const request of agent.requests) expect(raisedBy.get(request.id)).toBe(agent.name)
    }
  })
})
