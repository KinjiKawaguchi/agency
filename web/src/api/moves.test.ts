import { isWaiting, openItems } from '@/entities/request'
import { teamOf } from '@/test/views'
import { nextMoment, withMoves, type Move } from './moves'
import { sampleTeamView } from './teamview'
import { answerKey, requestKey, wordsKey, type Team } from './teams'

const [first, second, optionless] = sampleTeamView.requests
if (first === undefined || second === undefined || optionless === undefined) throw new Error('The sample team has three requests.')
const key = requestKey(sampleTeamView, second)
const HELD = { at: '2026-11-24T12:00:00Z', until: '2026-11-25T09:00:00Z' }
const TALK = { isUnread: false }

const team = (over: Partial<Team> = {}): Team => ({ ...teamOf(sampleTeamView), hasGroups: true, ...over })
/** Which group the request is in, as the list reads it. */
const groupOf = (of: Team, id = second.id): string => {
  const item = openItems([of]).find((one) => one.request.id === id)
  if (item?.isMine !== true) return 'none'
  return item.held !== undefined ? 'held' : item.inTalk !== undefined ? 'inTalk' : 'waits'
}
const countWaitingOnOwner = (teams: readonly Team[]): number => openItems(teams).filter(isWaiting).length
const others = (of: Team): readonly string[] => sampleTeamView.requests.filter(({ id }) => id !== second.id).map(({ id }) => groupOf(of, id))

describe('withMoves', () => {
  it('moves a request that waits to those put off, with its time, and off the count, and no other request', () => {
    const now = withMoves(team(), 1, [{ key, into: { held: HELD } }])
    expect(groupOf(now)).toBe('held')
    expect(now.held?.get(second.id)).toEqual(HELD)
    expect(others(now)).toEqual(others(team()))
    expect(countWaitingOnOwner([now])).toBe(countWaitingOnOwner([team()]) - 1)
  })

  it('brings one that was put off, or in talk, back among those that wait', () => {
    const mine = new Set([first.id, optionless.id])
    for (const group of [{ held: new Map([[second.id, HELD]]) }, { inTalk: new Map([[second.id, TALK]]) }]) {
      const now = withMoves(team({ mine, ...group }), 1, [{ key, into: {} }])
      expect(groupOf(now)).toBe('waits')
      expect(countWaitingOnOwner([now])).toBe(countWaitingOnOwner([team()]))
    }
  })

  it.each([['the request', wordsKey(key)], ['what its envelope answers', wordsKey(answerKey(sampleTeamView, second.answerWith))]])('takes a comment named by %s off its hold and off an earlier reply, into talk', (_, name) => {
    const move: Move = { key: name, into: { inTalk: TALK } }
    expect(groupOf(withMoves(team(), 1, [move]))).toBe('inTalk')
    const held = withMoves(team({ mine: new Set(), held: new Map([[second.id, HELD]]) }), 1, [move])
    expect([groupOf(held), held.held?.size]).toEqual(['inTalk', 0])
    const replied = withMoves(team({ mine: new Set(), inTalk: new Map([[second.id, { isUnread: true, repliedAt: HELD.at }]]) }), 1, [move])
    expect(replied.inTalk?.get(second.id)).toEqual(TALK)
  })

  it('leaves a request without options where it is when words are sent to it: they decide it', () => {
    const words = wordsKey(requestKey(sampleTeamView, optionless))
    expect(optionless.options).toEqual([])
    expect(groupOf(withMoves(team(), 1, [{ key: words, into: { inTalk: TALK } }]), optionless.id)).toBe('waits')
  })

  it('takes the mark of a change off what is put off or commented on, and leaves it on what is taken back', () => {
    const changed = new Set([first.id, second.id])
    expect(withMoves(team({ changed }), 1, [{ key, into: { held: HELD } }]).changed).toEqual(new Set([first.id]))
    expect(withMoves(team({ changed }), 1, [{ key: wordsKey(key), into: { inTalk: TALK } }]).changed).toEqual(new Set([first.id]))
    expect(withMoves(team({ changed }), 1, [{ key, into: {} }]).changed).toEqual(changed)
  })

  it('gives the same team back where there is nothing to lay over it', () => {
    const read = team()
    expect(withMoves(read, 1, [])).toBe(read)
    expect(withMoves(read, 5, [{ key, into: { held: HELD }, takenAt: 4 }])).toBe(read)
    expect(withMoves(read, 1, [{ key: 'acme:web:other', into: { held: HELD } }])).toBe(read)
  })

  it('does not bring back a request that is no longer the viewer’s, and makes no group a node does not have', () => {
    const gone = team({ mine: new Set([first.id]) })
    expect(withMoves(gone, 1, [{ key, into: {} }])).toBe(gone)
    const plain = teamOf(sampleTeamView)
    expect(withMoves(plain, 1, [{ key: wordsKey(key), into: { inTalk: TALK } }])).toBe(plain)
  })

  it('takes a reading that began after the write was taken as it is, and lays the write over one that began before, whenever that ends', () => {
    const before = nextMoment()
    const takenAt = nextMoment()
    const after = nextMoment()
    const move = { key, into: { held: HELD }, takenAt }
    expect(groupOf(withMoves(team(), before, [move]))).toBe('held')
    // The node may say otherwise by then: its proposal changed, or another device took it back.
    expect(groupOf(withMoves(team(), after, [move]))).toBe('waits')
  })

  it('goes by the last write that the reading may not have', () => {
    const put = { key, into: { held: HELD } }
    const back = { key, into: {} }
    expect(groupOf(withMoves(team(), 1, [put, back]))).toBe('waits')
    // Read with the first write in it, while the second is on its way.
    expect(groupOf(withMoves(team({ mine: new Set(), held: new Map([[second.id, HELD]]) }), 3, [{ ...put, takenAt: 2 }, back]))).toBe('waits')
    // The second one was refused: the first stands.
    expect(groupOf(withMoves(team(), 1, [{ ...put, takenAt: 2 }]))).toBe('held')
  })
})
