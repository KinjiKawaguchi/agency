import { isWaiting, openItems } from '@/entities/request'
import { teamOf } from '@/test/views'
import { holdKey, nextMoment, withMoves, type Move } from './moves'
import { sampleTeamView } from './teamview'
import { answerKey, requestKey, wordsKey, type Team } from './teams'

const [first, second, optionless] = sampleTeamView.requests
if (first === undefined || second === undefined || optionless === undefined) throw new Error('The sample team has three requests.')
const itemKey = requestKey(sampleTeamView, second)
const key = holdKey(itemKey)
const HELD = { at: '2026-11-24T12:00:00Z', until: '2026-11-25T09:00:00Z' }
const TALK = { isUnread: false }

const team = (over: Partial<Team> = {}): Team => ({ ...teamOf(sampleTeamView), hasGroups: true, ...over })
const itemOf = (of: Team, id = second.id) => openItems([of]).find((one) => one.request.id === id)
/** Which group the request is in, as the list reads it. */
const groupOf = (of: Team, id = second.id): string => {
  const item = itemOf(of, id)
  if (item?.isMine !== true) return 'none'
  return item.held !== undefined ? 'held' : item.inTalk !== undefined ? 'inTalk' : 'waits'
}
const countWaitingOnOwner = (teams: readonly Team[]): number => openItems(teams).filter(isWaiting).length
const others = (of: Team): readonly string[] => sampleTeamView.requests.filter(({ id }) => id !== second.id).map(({ id }) => groupOf(of, id))

describe('withMoves', () => {
  it('moves a request that waits to those put off, with its time, and off the count, and no other request', () => {
    const now = withMoves(team(), 1, [{ key, into: { held: HELD } }])
    expect(groupOf(now)).toBe('held')
    expect(itemOf(now)?.held).toEqual(HELD)
    expect([itemOf(team())?.canPutOff, itemOf(now)?.canPutOff]).toEqual([true, undefined])
    expect(others(now)).toEqual(others(team()))
    expect(countWaitingOnOwner([now])).toBe(countWaitingOnOwner([team()]) - 1)
  })

  it('brings one that was put off, or in talk, back among those that wait', () => {
    const mine = new Set([first.id, optionless.id])
    for (const group of [{ held: new Map([[second.id, HELD]]) }, { inTalk: new Map([[second.id, TALK]]) }]) {
      const now = withMoves(team({ mine, ...group }), 1, [{ key, into: {} }])
      expect(groupOf(now)).toBe('waits')
      expect(itemOf(now)?.canPutOff).toBe(true)
      expect(countWaitingOnOwner([now])).toBe(countWaitingOnOwner([team()]))
    }
  })

  it.each([['the request', wordsKey(itemKey)], ['what its envelope answers', wordsKey(answerKey(sampleTeamView, second.answerWith))]])('takes a comment named by %s off its hold and off an earlier reply, into talk', (_, name) => {
    const move: Move = { key: name, into: { inTalk: TALK } }
    expect(groupOf(withMoves(team(), 1, [move]))).toBe('inTalk')
    const held = withMoves(team({ mine: new Set(), held: new Map([[second.id, HELD]]) }), 1, [move])
    expect([groupOf(held), itemOf(held)?.held]).toEqual(['inTalk', undefined])
    const replied = withMoves(team({ mine: new Set(), inTalk: new Map([[second.id, { isUnread: true, repliedAt: HELD.at }]]) }), 1, [move])
    expect(itemOf(replied)?.inTalk).toEqual(TALK)
  })

  it('leaves a request without options where it is when words are sent to it: they decide it', () => {
    const words = wordsKey(requestKey(sampleTeamView, optionless))
    expect(optionless.options).toEqual([])
    expect(groupOf(withMoves(team(), 1, [{ key: words, into: { inTalk: TALK } }]), optionless.id)).toBe('waits')
  })

  it('is not moved by a decision on it, which is kept under the key of the request itself', () => {
    expect(groupOf(withMoves(team(), 1, [{ key: itemKey, into: { inTalk: TALK } }]))).toBe('waits')
  })

  it('leaves what the node said of the groups as it was read, so that a move, or its end, is no news', () => {
    expect(withMoves(team(), 1, [{ key, into: { held: HELD } }]).mine).toEqual(team().mine)
  })

  it('takes the mark of a change off what is put off or commented on, and leaves it on what is taken back', () => {
    const changed = new Set([first.id, second.id])
    const marked = (move: Move) => openItems([withMoves(team({ changed }), 1, [move])]).filter((item) => item.hasChanged).map((item) => item.request.id)
    expect(marked({ key, into: { held: HELD } })).toEqual([first.id])
    expect(marked({ key: wordsKey(itemKey), into: { inTalk: TALK } })).toEqual([first.id])
    expect(new Set(marked({ key, into: {} }))).toEqual(changed)
  })

  it('gives the same team back where there is nothing to lay over it', () => {
    const read = team()
    expect(withMoves(read, 1, [])).toBe(read)
    expect(withMoves(read, 5, [{ key, into: { held: HELD }, takenAt: 4 }])).toBe(read)
    const elsewhere = withMoves(read, 1, [{ key: holdKey('acme:web:other'), into: { held: HELD } }])
    expect(openItems([elsewhere])).toEqual(openItems([read]))
  })

  it('does not bring back a request that is no longer the viewer’s, and makes no group a node does not have', () => {
    const gone = team({ mine: new Set([first.id]) })
    expect(groupOf(withMoves(gone, 1, [{ key, into: {} }]))).toBe('none')
    expect(itemOf(withMoves(gone, 1, [{ key, into: { held: HELD } }]))?.isMine).toBe(false)
    const plain = teamOf(sampleTeamView)
    expect(withMoves(plain, 1, [{ key: wordsKey(itemKey), into: { inTalk: TALK } }])).toBe(plain)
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
