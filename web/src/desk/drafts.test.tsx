import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { draftOf, loadDrafts, readStoredDrafts } from './drafts'

describe('drafts', () => {
  it('survive a reload of the page, so signing in again does not cost what was written', async () => {
    const user = userEvent.setup()
    const first = renderApp()
    await user.click(await screen.findByRole('radio', { name: /Reject/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not this quarter.')
    first.unmount()

    renderApp()
    expect(await screen.findByRole('textbox', { name: /^Comment/ })).toHaveValue('Not this quarter.')
    expect(screen.getByRole('radio', { name: /Reject/ })).toBeChecked()
  })

  it('are forgotten once sent', async () => {
    const user = userEvent.setup()
    const first = renderApp()
    await user.click(await screen.findByRole('radio', { name: /Approve/ }))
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
