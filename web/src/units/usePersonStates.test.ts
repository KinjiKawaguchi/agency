import type { Team } from '../api/teams'
import { readPersons } from './usePersonStates'

const teamOf = (org: string, team: string, people: ReadonlyArray<{ id: string; state: 'working' | 'idle' | 'away' | 'unknown'; since?: string; status?: string; kind?: 'agent' | 'human' }>, personParties: ReadonlyArray<[string, string]>, agentParties: ReadonlyArray<[string, string]> = [], viewer?: string): Team =>
  ({
    viewer,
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

  it('keeps the state a team knows when another team of a person in two does not know it, whichever is read first', () => {
    const known = teamOf('acme', 'app', [{ id: 'owner', state: 'working', status: 'Reviewing' }], [['owner', 'dana']])
    const unknown = teamOf('acme', 'web', [{ id: 'dana-w', state: 'unknown', status: 'No news' }], [['dana-w', 'dana']])
    for (const teams of [[known, unknown], [unknown, known]]) {
      const reading = readPersons(teams, 'acme').get('dana')
      expect(reading?.state).toBe('working')
      expect(reading?.note).toBe('Reviewing')
      expect(reading?.teamNames).toEqual(new Map([['acme/app', 'owner'], ['acme/web', 'dana-w']]))
    }
  })

  it('keeps a state the team does not know as unknown, which a screen does not draw', () => {
    expect(readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'unknown' }], [['owner', 'dana']])], 'acme').get('dana')?.state).toBe('unknown')
  })

  describe('of the viewer', () => {
    it('is what the team says of its own name for the viewer when no entry names them: the viewer is the one it answers for', () => {
      const readings = readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'working', status: 'Reviewing' }], [], [], 'owner')], 'acme', 'bob')
      expect(readings.get('bob')).toEqual({ state: 'working', since: undefined, note: 'Reviewing', teamNames: new Map([['acme/app', 'owner']]) })
    })

    it('is not taken when an entry names that participant as another person, nor when an entry names the viewer', () => {
      const named = teamOf('acme', 'app', [{ id: 'owner', state: 'working' }], [['owner', 'dana']], [], 'owner')
      expect(readPersons([named], 'acme', 'bob').has('bob')).toBe(false)
      const own = teamOf('acme', 'app', [{ id: 'bob-a', state: 'working' }, { id: 'owner', state: 'idle' }], [['bob-a', 'bob']], [], 'owner')
      expect(readPersons([own], 'acme', 'bob').get('bob')?.teamNames).toEqual(new Map([['acme/app', 'bob-a']]))
    })

    it('is not taken for anyone but the viewer, for a team that does not address the viewer, or for another org', () => {
      const team = teamOf('acme', 'app', [{ id: 'owner', state: 'working' }], [], [], 'owner')
      expect(readPersons([team], 'acme', 'bob').has('carol')).toBe(false)
      expect(readPersons([team], 'acme').size).toBe(0)
      expect(readPersons([teamOf('acme', 'app', [{ id: 'owner', state: 'working' }], [])], 'acme', 'bob').size).toBe(0)
      expect(readPersons([teamOf('club', 'shop', [{ id: 'owner', state: 'working' }], [], [], 'owner')], 'acme', 'bob').size).toBe(0)
    })
  })
})
