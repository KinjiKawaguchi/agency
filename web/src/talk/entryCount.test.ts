import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'
import { complete, loading, unreadable } from '../reading/reading'
import { talkEntryCount } from './entryCount'
import type { TalkAccess } from './useTalkAccess'

const agent = (talkWith: string, unread?: number): ShownAgent => ({
  org: 'acme',
  team: 'app',
  teamLabel: 'App',
  talkWith,
  label: talkWith,
  isAwaitingReply: false,
  takesCustody: [],
  ...(unread === undefined ? {} : { unread }),
})
const available = (agents: readonly ShownAgent[], unavailable: ConversationListAnswer['unavailable'] = []): TalkAccess => ({ status: 'available', list: { agents, unavailable } })
const listed = complete(true)

describe('the count of the talk entry', () => {
  it('is the sum of the node’s counts: 3 and 2 make 5', () => {
    expect(talkEntryCount(available([agent('release', 3), agent('research', 2), agent('review', 0)]), listed)).toEqual({ status: 'known', count: 5 })
  })

  it('is a known 0, not nothing, when the node counted and none is new', () => {
    expect(talkEntryCount(available([agent('release', 0)]), listed)).toEqual({ status: 'known', count: 0 })
    expect(talkEntryCount(available([]), listed)).toEqual({ status: 'known', count: 0 })
  })

  it('is no number while any count is missing, however many others are there', () => {
    expect(talkEntryCount(available([agent('release', 3), agent('research')]), listed)).toEqual({ status: 'unreadable' })
  })

  it('is no number when a team could not be read: the rest would be a lower bound', () => {
    expect(talkEntryCount(available([agent('release', 3)], [{ org: 'acme', team: 'web' }]), listed)).toEqual({ status: 'unreadable' })
  })

  it('is no number when the list could not be read', () => {
    expect(talkEntryCount({ status: 'unknown', error: new Error('down') }, listed)).toEqual({ status: 'unreadable' })
  })

  it('is asked while the list or what the node keeps is still being read, never a 0', () => {
    expect(talkEntryCount({ status: 'loading' }, listed)).toEqual({ status: 'loading' })
    expect(talkEntryCount(available([agent('release', 3)]), loading())).toEqual({ status: 'loading' })
  })

  it('is none for a node that keeps no read marks, however the list looks, and where there are no conversations for the viewer', () => {
    expect(talkEntryCount(available([agent('release', 3)]), complete(false))).toEqual({ status: 'none' })
    expect(talkEntryCount({ status: 'none' }, listed)).toEqual({ status: 'none' })
  })

  it('is no number when what the node keeps could not be read', () => {
    expect(talkEntryCount(available([agent('release', 3)]), unreadable([]))).toEqual({ status: 'unreadable' })
  })
})
