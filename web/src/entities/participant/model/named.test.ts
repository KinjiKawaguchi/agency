import type { Team } from '@/api/teams'
import { memberOf, participantOf, type Named } from './named'

const person = (id: string, more: object = {}) => ({ id, label: `Label ${id}`, kind: 'agent', role: 'member', state: 'idle', status: '', holding: [], ...more })
const team = {
  view: { org: 'acme', team: 'app', people: [person('lead', { talkWith: 'chat-lead' }), person('backend'), person('me', { kind: 'human' }), person('bob', { kind: 'human' })] },
  viewer: 'me',
  agentParties: new Map([['lead', 'app-lead'], ['backend', 'app-backend']]),
  personParties: new Map([['bob', 'robert']]),
} as unknown as Team
const who = (more: Partial<Named>): Named => ({ name: 'Label lead', kind: 'agent', org: 'acme', team: 'app', teamLabel: 'App', ...more })

describe('who a name is', () => {
  it('is found by the name of the runtime, by what a message to them names, or by the org’s own id', () => {
    expect(participantOf(who({ participant: 'backend' }), team)?.id).toBe('backend')
    expect(participantOf(who({ talkWith: 'chat-lead' }), team)?.id).toBe('lead')
    expect(participantOf(who({ member: 'app-backend' }), team)?.id).toBe('backend')
    expect(participantOf(who({ member: 'robert' }), team)?.id).toBe('bob')
    // A runtime that names no one a message can go to still has the org's id.
    expect(participantOf(who({ talkWith: 'gone', member: 'app-lead' }), team)?.id).toBe('lead')
  })

  it('is never found by the label alone, nor by an id of another kind', () => {
    expect(participantOf(who({}), team)).toBeUndefined()
    expect(participantOf(who({ participant: 'app-lead' }), team)).toBeUndefined()
    expect(participantOf(who({ participant: 'gone', member: 'app-lead' }), team)).toBeUndefined()
    expect(memberOf(who({}), team, 'alice')).toBeUndefined()
  })

  it('is the member the node says, and the viewer for the participant the team calls the viewer', () => {
    expect(memberOf(who({ participant: 'lead' }), team, 'alice')).toBe('app-lead')
    expect(memberOf(who({ participant: 'bob' }), team, 'alice')).toBe('robert')
    expect(memberOf(who({ participant: 'me' }), team, 'alice')).toBe('alice')
    expect(memberOf(who({ participant: 'me' }), team, undefined)).toBeUndefined()
  })

  it('is what the screen has where it has the org’s id, and not known without the team', () => {
    expect(memberOf(who({ member: 'someone', participant: 'lead' }), team, 'alice')).toBe('someone')
    expect(memberOf(who({ participant: 'lead' }), undefined, 'alice')).toBeUndefined()
    expect(participantOf(who({ participant: 'lead' }), undefined)).toBeUndefined()
  })
})
