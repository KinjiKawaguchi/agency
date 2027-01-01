import { sampleTeamView } from '@/api/teamview'
import type { DeskItem } from '@/entities/request'
import { choiceOf } from './choice'
import { keepHeld } from './heldNote'
import { setSigningNow } from './signing'
import { takeUnsent } from './unsent'

// What an account gave and was not sent is told to that account, once.

const TITLES = ['Add a second frontend agent']
const [request] = sampleTeamView.requests
const item = { key: 'acme:app:1', request, view: sampleTeamView } as DeskItem

beforeEach(() => window.sessionStorage.clear())
afterEach(() => setSigningNow([]))

it('is told once, and to its own account', () => {
  keepHeld('alice', TITLES)
  expect(takeUnsent('bob')).toEqual([])
  expect(takeUnsent('alice')).toEqual(TITLES)
  expect(takeUnsent('alice')).toEqual([])
})

it('waits while the page signs an answer of the account, and not for one of another account', () => {
  keepHeld('alice', TITLES)
  setSigningNow([choiceOf(item, { text: '', choice: null }, 'alice')])
  expect(takeUnsent('alice')).toEqual([])
  setSigningNow([choiceOf(item, { text: '', choice: null }, 'bob')])
  expect(takeUnsent('alice')).toEqual(TITLES)
})

it('is not read from a note with no word of whose it is, which is kept no longer', () => {
  window.sessionStorage.setItem('agency.heldAnswers', JSON.stringify(TITLES))
  expect(takeUnsent('alice')).toEqual([])
  expect(window.sessionStorage.getItem('agency.heldAnswers')).toBeNull()
})
