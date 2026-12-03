import type { Team } from '../api/teams'
import { readPersons } from './usePersonStates'

const teamOf = (org: string, team: string, people: ReadonlyArray<{ id: string; state: 'working' | 'idle' | 'away' | 'unknown'; since?: string; status?: string; kind?: 'agent' | 'human' }>, personParties: ReadonlyArray<[string, string]>, agentParties: ReadonlyArray<[string, string]> = []): Team =>
  ({
    view: { org, team, people: people.map((person) => ({ kind: 'human', since: undefined, status: '', ...person })) },
    personParties: new Map(personParties),
    agentParties: new Map(agentParties),
  }) as unknown as Team

describe('what the teams say of a person', () => {
  it('is the state, since and one line of the participant the node says is the person, with the name each team gives them', () => {
    const readings = readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'working', since: '2026-11-24T11:40:00Z', status: 'Reviewing app#12' }], [['owner', 'dana']])], 'acme')
    expect(readings.get('dana')).toEqual({ state: 'working', since: '2026-11-24T11:40:00Z', note: 'Reviewing app#12', teamNames: new Map([['acme/app', 'owner']]) })
  })

  it('keeps the name of every team that names the person, since a name is only theirs in the team that gives it', () => {
    const readings = readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'idle' }], [['owner', 'dana']]), teamOf('acme', 'web', [{ id: 'dana-w', state: 'working' }], [['dana-w', 'dana']])], 'acme')
    expect(readings.get('dana')?.teamNames).toEqual(new Map([['acme/app', 'owner'], ['acme/web', 'dana-w']]))
  })

  it('says nothing of a participant the node does not name as a person: a name or a label is never matched', () => {
    const readings = readPersons([teamOf('acme', 'app', [{ id: 'dana', state: 'working' }, { id: 'lead', state: 'working', kind: 'agent' }], [], [['lead', 'app-lead']])], 'acme')
    expect(readings.size).toBe(0)
  })

  it('says nothing of a team that is another org’s, and nothing of a team whose node does not send the join', () => {
    expect(readPersons([teamOf('club', 'shop', [{ id: 'owner', state: 'working' }], [['owner', 'dana']])], 'acme').size).toBe(0)
    expect(readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'working' }], [])], 'acme').size).toBe(0)
  })

  it('does not read an agent’s party as a person’s', () => {
    expect(readPersons([teamOf('acme', 'app', [{ id: 'lead', state: 'working', kind: 'agent' }], [], [['lead', 'app-lead']])], 'acme').has('app-lead')).toBe(false)
  })

  it('keeps a state the team does not know as unknown, which a screen does not draw', () => {
    expect(readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'unknown' }], [['owner', 'dana']])], 'acme').get('dana')?.state).toBe('unknown')
  })
})
