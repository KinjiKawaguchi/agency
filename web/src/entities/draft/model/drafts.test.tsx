import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { choiceAfterPress, draftFromKept, draftOf, isDraft, loadDrafts, readStoredDrafts, saveDrafts, withDraft, withoutDraft, type Drafts } from './drafts'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

describe('drafts', () => {
  it('survive a reload of the page, so signing in again does not cost what was written', async () => {
    const user = userEvent.setup()
    const first = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not this quarter.')
    first.unmount()

    renderApp({ path: PROPOSAL_OPEN })
    expect((await openDecide()).getByRole('textbox', { name: /^Comment/ })).toHaveValue('Not this quarter.')
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('are forgotten once sent', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const first = renderApp({ path: PROPOSAL_OPEN, node, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Go.')
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The decision is kept and the desk has moved on: what was typed is forgotten, so that a reload does not bring it back.
    await waitFor(() => expect(draftOf(loadDrafts(), 'acme:app:r-20261124-113000-c3d4')).toEqual({ text: '', choice: null }))
    first.unmount()

    renderApp({ path: '/desk', node, enrolled: true })
    // The proposal is gone from the pile, and the next request to decide has nothing written in it.
    await user.click(await screen.findByRole('option', { name: /Drop support for the old export format/ }))
    expect((await openDecide('Drop support for the old export format?')).getByRole('textbox', { name: 'Your answer' })).toHaveValue('')
  })

  it('keeps the entries that read and says the store holds one that does not, and says nothing for an empty list, no value, or storage that cannot be read', () => {
    const good = ['acme:app:r-1', { text: 'Go.', choice: 'yes' }]
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([good, ['acme:app:r-2', { text: 5 }]]))
    const mixed = readStoredDrafts()
    expect([...mixed.drafts.keys()]).toEqual(['acme:app:r-1'])
    expect(mixed.isUnreadable).toBe(true)

    window.sessionStorage.setItem('agency.drafts', JSON.stringify([good]))
    expect(readStoredDrafts().isUnreadable).toBe(false)
    window.sessionStorage.setItem('agency.drafts', '[]')
    expect(readStoredDrafts()).toEqual({ drafts: new Map(), isUnreadable: false })
    window.sessionStorage.removeItem('agency.drafts')
    expect(readStoredDrafts().isUnreadable).toBe(false)

    const blocked = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new DOMException('Access is denied.', 'SecurityError')
    })
    expect(readStoredDrafts()).toEqual({ drafts: new Map(), isUnreadable: false })
    blocked.mockRestore()
    window.sessionStorage.setItem('agency.drafts', 'null')
    expect(readStoredDrafts().isUnreadable).toBe(true)
  })

  it('are ignored when what is stored is not drafts', async () => {
    window.sessionStorage.setItem('agency.drafts', '{"not":"a list"}')
    renderApp({ path: PROPOSAL_OPEN })
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('')
  })
})

describe('drafts of two fields of one tab', () => {
  const none: Drafts = new Map()

  it('are written as what changed, so a field does not put back what another field of the tab changed', () => {
    const mine = withDraft(none, 'request', { text: 'my comment' })
    saveDrafts(mine)
    // Another field of the tab (the talk window's) wrote its own draft over the same store, which this field's copy knows nothing of.
    saveDrafts(withDraft(loadDrafts(), 'talk:acme:app:lead', { text: 'is the build green' }))
    saveDrafts(withDraft(mine, 'request', { text: 'my comment, longer' }), mine)
    expect(draftOf(loadDrafts(), 'request').text).toBe('my comment, longer')
    expect(draftOf(loadDrafts(), 'talk:acme:app:lead').text).toBe('is the build green')
  })

  it('forgets a draft that the field forgot, and only that one', () => {
    const both = withDraft(withDraft(none, 'one', { text: 'a' }), 'two', { text: 'b' })
    saveDrafts(both)
    saveDrafts(withoutDraft(both, 'one'), both)
    expect([...loadDrafts().keys()]).toEqual(['two'])
  })

  it('leaves what it did not change as it is, even where the field’s copy was out of date', () => {
    const stale = withDraft(none, 'one', { text: 'old' })
    saveDrafts(withDraft(none, 'one', { text: 'newer, from another field' }))
    saveDrafts(withDraft(stale, 'two', { text: 'b' }), stale)
    expect(draftOf(loadDrafts(), 'one').text).toBe('newer, from another field')
    expect(draftOf(loadDrafts(), 'two').text).toBe('b')
  })

  it('is written as it is when the field has written nothing before', () => {
    saveDrafts(withDraft(none, 'one', { text: 'a' }))
    saveDrafts(withDraft(none, 'two', { text: 'b' }))
    expect([...loadDrafts().keys()]).toEqual(['two'])
  })

  it('says whether the write worked', () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('full')
    })
    expect(saveDrafts(withDraft(none, 'one', { text: 'a' }), none)).toBe(false)
    vi.restoreAllMocks()
    expect(saveDrafts(withDraft(none, 'one', { text: 'a' }), none)).toBe(true)
  })
})

describe('the choice after an option is pressed', () => {
  it('is the option when none or another is chosen, and nothing when it was the chosen one', () => {
    expect(choiceAfterPress(null, 'approve')).toBe('approve')
    expect(choiceAfterPress('reject', 'approve')).toBe('approve')
    expect(choiceAfterPress('approve', 'approve')).toBeNull()
  })
})

describe('a draft as it is kept', () => {
  const PLACE = { id: 'overview-1', heading: 'Overview' }

  it.each([
    ['words and no option', { text: '', choice: null }],
    ['words and an option', { text: 'Go.', choice: 'approve' }],
    ['a place of a page', { text: 'Go.', choice: null, place: PLACE }],
    ['a place that is none', { text: 'Go.', choice: null, place: undefined }],
    ['a place whose id is one character', { text: '', choice: null, place: { id: 'A', heading: 'H' } }],
    ['a place whose id is a hundred characters', { text: '', choice: null, place: { id: `a${'-'.repeat(99)}`, heading: 'H' } }],
  ])('is %s', (_name, value) => {
    expect(isDraft(value)).toBe(true)
  })

  it.each([
    ['nothing', null],
    ['a word', 'text'],
    ['a number', 5],
    ['no words', { choice: null }],
    ['words that are not text', { text: 5, choice: null }],
    ['no option field', { text: '' }],
    ['an option that is a number', { text: '', choice: 5 }],
    ['an option that is none', { text: '', choice: undefined }],
    ['a place that is a word', { text: '', choice: null, place: 'overview' }],
    ['a place that is nothing', { text: '', choice: null, place: null }],
    ['a place with no id', { text: '', choice: null, place: { heading: 'H' } }],
    ['a place whose id is a number', { text: '', choice: null, place: { id: 5, heading: 'H' } }],
    ['a place whose id starts with a dash', { text: '', choice: null, place: { id: '-a', heading: 'H' } }],
    ['a place whose id is empty', { text: '', choice: null, place: { id: '', heading: 'H' } }],
    ['a place whose id has a space', { text: '', choice: null, place: { id: 'a b', heading: 'H' } }],
    ['a place whose id is a hundred and one characters', { text: '', choice: null, place: { id: `a${'-'.repeat(100)}`, heading: 'H' } }],
    ['a place with no heading', { text: '', choice: null, place: { id: 'a' } }],
    ['a place whose heading is a number', { text: '', choice: null, place: { id: 'a', heading: 5 } }],
    ['a place whose heading is empty', { text: '', choice: null, place: { id: 'a', heading: '' } }],
  ])('is not a draft with %s', (_name, value) => {
    expect(isDraft(value)).toBe(false)
  })

  it('is read back from the store only as an entry of a key and a draft', () => {
    const draft = { text: 'x', choice: null }
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([{ 0: 'k', 1: draft }, [5, draft], ['k'], ['k2', { text: 5 }], ['ok', draft]]))
    const read = readStoredDrafts()
    expect([...read.drafts.keys()]).toEqual(['ok'])
    expect(read.isUnreadable).toBe(true)
  })

  it('is given back by the outbox as it is when its place is of a page’s form, and as its words and option when not', () => {
    expect(draftFromKept({ text: 'Go.', choice: 'a', place: PLACE })).toEqual({ text: 'Go.', choice: 'a', place: PLACE })
    expect(draftFromKept({ text: 'Go.', choice: 'a', place: { id: ' bad', heading: 'H' } })).toStrictEqual({ text: 'Go.', choice: 'a' })
    expect(draftFromKept({ text: 'Go.', choice: null })).toStrictEqual({ text: 'Go.', choice: null })
  })
})

describe('what a field writes of its drafts', () => {
  const none: Drafts = new Map()
  const base = { text: 'words', choice: 'a', place: { id: 'p1', heading: 'Heading' } }

  it.each([
    ['its words', { text: 'other words' }],
    ['its option', { choice: 'b' }],
    ['the id of its place', { place: { id: 'p2', heading: 'Heading' } }],
    ['the heading of its place', { place: { id: 'p1', heading: 'Other heading' } }],
    ['its place, which it lost', { place: undefined }],
  ])('includes a draft that changed in %s', (_name, change) => {
    const before = withDraft(none, 'one', base)
    saveDrafts(before)
    const after = withDraft(before, 'one', change)
    expect(saveDrafts(after, before)).toBe(true)
    expect(loadDrafts().get('one')).toEqual(after.get('one'))
  })

  it('includes a draft that is new to the field, and one that got a place it had not', () => {
    const before = withDraft(none, 'one', { text: 'a', choice: null })
    saveDrafts(before)
    const after = withDraft(withDraft(before, 'one', { place: { id: 'p1', heading: 'H' } }), 'two', { text: 'b' })
    expect(saveDrafts(after, before)).toBe(true)
    expect([...loadDrafts()]).toEqual([...after])
  })

  it.each([
    ['a place', base],
    ['no place', { text: 'words', choice: 'a' }],
  ])('leaves out a draft with %s that is the same as it was, though the field holds it as another copy, so what another field wrote is not put back', (_name, same) => {
    const before = withDraft(none, 'one', same)
    saveDrafts(withDraft(none, 'one', { text: 'newer, from another field', choice: null }))
    const copy: Drafts = new Map(structuredClone([...before]))
    expect(saveDrafts(withDraft(copy, 'two', { text: 'b' }), before)).toBe(true)
    expect(draftOf(loadDrafts(), 'one').text).toBe('newer, from another field')
    expect(draftOf(loadDrafts(), 'two').text).toBe('b')
  })
})
