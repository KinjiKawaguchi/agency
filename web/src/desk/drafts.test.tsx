import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { choiceAfterPress, draftOf, loadDrafts, readStoredDrafts, saveDrafts, withDraft, withoutDraft, type Drafts } from './drafts'

describe('drafts', () => {
  it('survive a reload of the page, so signing in again does not cost what was written', async () => {
    const user = userEvent.setup()
    const first = renderApp()
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not this quarter.')
    first.unmount()

    renderApp()
    expect(await screen.findByRole('textbox', { name: /^Comment/ })).toHaveValue('Not this quarter.')
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('are forgotten once sent', async () => {
    const user = userEvent.setup()
    const first = renderApp()
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Go.')
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The decision is kept and the desk has moved on: what was typed is forgotten, so that a reload does not bring it back.
    await waitFor(() => expect(draftOf(loadDrafts(), 'acme:app:r-20261124-113000-c3d4')).toEqual({ text: '', choice: null }))
    first.unmount()

    renderApp()
    // The proposal is gone from the pile and the next request is open, with nothing written in it.
    expect(await screen.findByRole('textbox', { name: /^Your answer|^Comment/ })).toHaveValue('')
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
    renderApp()
    expect(await screen.findByRole('textbox', { name: /^Comment/ })).toHaveValue('')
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
