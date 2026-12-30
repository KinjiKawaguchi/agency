import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { TeamSnapshot } from '@/api/clientApi'
import type { TeamRequest } from '@/api/teamview'
import { requestParts } from '@/i18n/en/requestParts'
import { settingsLook } from '@/i18n/en/settingsLook'
import { requestParts as jaRequestParts } from '@/i18n/ja/requestParts'
import { settingsLook as jaSettingsLook } from '@/i18n/ja/settingsLook'
import { openComments, openDecide } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'
const QUESTION = 'Which database should the app use in production?'

const dialog = (name = 'Decide on “Approve”?') => screen.findByRole('alertdialog', { name })

const revisions: Record<string, (item: TeamRequest) => TeamRequest> = {
  title: (item) => ({ ...item, title: 'The revised proposal' }),
  context: (item) => ({ ...item, context: 'The proposal now has a different cost.' }),
  document: (item) => ({ ...item, document: '# Revised proposal' }),
  option: (item) => ({ ...item, options: item.options.map((choice) => choice.key === 'approve' ? { ...choice, text: 'Approve for one month' } : choice) }),
}

describe('the confirmation before deciding', () => {
  it.each(Object.entries(revisions).flatMap(([field, revise]) => [true, false].map((confirmBefore) => ({ field, revise, confirmBefore }))))('holds a decision if the request changes its $field with regular confirmation set to $confirmBefore', async ({ field, revise, confirmBefore }) => {
    const user = userEvent.setup()
    const node = createTestNode()
    let changed = false
    const client = createApiClient(async (request) => {
      const response = await node.handle(request)
      if (!changed || !new URL(request.url).pathname.endsWith('/teams/app/view')) return response
      const snapshot = await response.json() as TeamSnapshot
      return Response.json({ ...snapshot, view: { ...snapshot.view, requests: snapshot.view.requests.map((item) => item.title === PROPOSAL ? revise(item) : item) } })
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true, confirmBefore })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Read before sending.')
    if (confirmBefore) {
      await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
      await dialog()
    }
    changed = true
    await refreshQueries(['team'])

    expect(await screen.findByText('The content changed')).toBeVisible()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'I have read it' }))
    expect((await openDecide(field === 'title' ? 'The revised proposal' : PROPOSAL)).getByRole('textbox', { name: /^Comment/ })).toHaveValue('Read before sending.')
    const option = field === 'option' ? 'Approve for one month' : 'Approve'
    await user.click(screen.getByRole('button', { name: `Decide with “${option}”` }))
    expect(await dialog(`Decide on “${option}”?`)).toBeVisible()
    expect(node.decisions()).toEqual([])
  })

  it('says back what is about to be signed, and sends it only when it is confirmed', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    expect(within(sheet).getByText('Start next week.')).toHaveClass('confirm-note')
    // That it is final stands in sight; who signs and where it goes is behind the info beside it.
    expect(within(sheet).getByText('This cannot be undone.').closest('[data-slot="info-content"]')).toBeNull()
    expect(within(sheet).getByRole('button', { name: 'About sending' })).toBeInTheDocument()
    expect(within(sheet).getByText(/^This browser signs it and sends it to the team’s node\./).closest('[data-slot="info-content"]')).not.toBeNull()
    expect(node.decisions()).toHaveLength(0)
    // Red is for what takes something away.
    expect(within(sheet).getByRole('button', { name: 'Decide' })).not.toHaveClass('bg-destructive')
    await user.click(within(sheet).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Start next week.' })
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('keeps what it says back when a number key is pressed under it, the chosen option’s number too', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    await user.keyboard('1')
    await user.keyboard('2')
    expect(sheet).toHaveAccessibleName('Decide on “Approve”?')
    await user.click(within(sheet).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve' })
  })

  it('holds j and k: the request it is about stays the open one', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await dialog()
    await user.keyboard('j')
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL, hidden: true })).toBeInTheDocument()
    expect(document.querySelector('.inbox-item h2')).toHaveTextContent(PROPOSAL)
  })

  it('puts the focus on the button that signs, so that Enter sends and does not close', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const send = within(await dialog()).getByRole('button', { name: 'Decide' })
    await waitFor(() => expect(send).toHaveFocus())
  })

  it('sends nothing when it is cancelled, by its button or by Escape, and keeps what was picked and written', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Wait.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    await openDecide()
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await dialog()
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(node.decisions()).toHaveLength(0)
    await openDecide()
    expect(screen.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Wait.')
  })

  it('is left by a press outside it, which sends nothing, and not by a press inside it', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    fireEvent.mouseDown(within(await dialog()).getByText('This cannot be undone.'))
    expect(screen.getByRole('alertdialog')).toBeInTheDocument()
    fireEvent.mouseDown(document.body)
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(node.decisions()).toHaveLength(0)
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  })

  it('is asked each time until it is turned off, and "do not ask again" turns it off for the next decision', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    // The next request asks again: the first was not turned off.
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.click((await openDecide(QUESTION)).getByRole('checkbox', { name: /SQLite/ }))
    await user.click(screen.getByRole('button', { name: 'Reply with “SQLite”' }))
    const sheet = await dialog('Reply with “SQLite”?')
    await user.click(within(sheet).getByRole('checkbox', { name: 'Don’t ask next time' }))
    await user.click(within(sheet).getByRole('button', { name: 'Reply' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(2))
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBe('off')
    // Now a decision is signed and sent when the button is pressed.
    await user.click(await screen.findByRole('button', { name: 'Next request' }))
    const box = await openDecide(PENDING)
    await user.type(box.getByRole('textbox', { name: 'Your answer' }), 'Drop it.')
    await user.click(box.getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(3))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('has a comment sent at once, as it decides nothing', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'A question first.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('asks whether to send the words, when a question is replied to with words alone', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const box = await openDecide(QUESTION)
    await user.type(box.getByRole('textbox', { name: /^Reply/ }), 'It depends on the budget.')
    await user.click(box.getByRole('button', { name: 'Reply' }))
    const sheet = await dialog('Send this?')
    expect(within(sheet).getByText('It depends on the budget.')).toBeInTheDocument()
    expect(within(sheet).getByRole('button', { name: 'Reply' })).toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
  })

  it('is asked for by the keys as it is by the button', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await dialog('Decide on “Reject”?')
    expect(node.decisions()).toHaveLength(0)
  })

  it('is one value with the switch of the settings, which turns it back on', async () => {
    const user = userEvent.setup()
    window.localStorage.setItem('agency.inbox.confirmBefore', 'off')
    renderApp({ confirmBefore: false, path: '/settings?item=look' })
    const switchOf = async () => screen.findByRole('switch', { name: 'Confirm before sending' })
    expect(await switchOf()).not.toBeChecked()
    await user.click(await switchOf())
    expect(await switchOf()).toBeChecked()
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBeNull()
  })

  it('has no quote where nothing was written, and says where the question is turned back on', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    expect(sheet.querySelector('.confirm-note')).toBeNull()
    expect(within(sheet).getByRole('checkbox', { name: 'Don’t ask next time' })).not.toBeChecked()
    expect(within(sheet).getByText(/“Confirm before sending” in the settings turns it back on\.$/)).toBeInTheDocument()
  })

  it('names the switch of the settings as the settings do, in both languages', () => {
    expect(requestParts.howSent).toContain(`“${settingsLook.confirm.label}”`)
    expect(jaRequestParts.howSent).toContain(`「${jaSettingsLook.confirm.label}」`)
  })
})
