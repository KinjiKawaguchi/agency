import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { choiceAfterPress, draftFromKept, draftOf, isDraft } from './drafts'
import { keptDrafts } from './keptDrafts'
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
    await waitFor(() => expect(draftOf(keptDrafts('alice').drafts, 'acme:app:r-20261124-113000-c3d4')).toEqual({ text: '', choice: null }))
    first.unmount()

    renderApp({ path: '/desk', node, enrolled: true })
    // The proposal is gone from the pile, and the next request to decide has nothing written in it.
    await user.click(await screen.findByRole('option', { name: /Drop support for the old export format/ }))
    expect((await openDecide('Drop support for the old export format?')).getByRole('textbox', { name: 'Your answer' })).toHaveValue('')
  })

  it('are ignored when what is stored is not drafts', async () => {
    window.sessionStorage.setItem('agency.drafts.alice', '{"not":"a list"}')
    renderApp({ path: PROPOSAL_OPEN })
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('')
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

  it('is given back by the outbox as it is when its place is of a page’s form, and as its words and option when not', () => {
    expect(draftFromKept({ text: 'Go.', choice: 'a', place: PLACE })).toEqual({ text: 'Go.', choice: 'a', place: PLACE })
    expect(draftFromKept({ text: 'Go.', choice: 'a', place: { id: ' bad', heading: 'H' } })).toStrictEqual({ text: 'Go.', choice: 'a' })
    expect(draftFromKept({ text: 'Go.', choice: null })).toStrictEqual({ text: 'Go.', choice: null })
  })
})
