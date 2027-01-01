import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { FakeRecognition, installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox, warmTalkPages } from '@/test/warmPages'
import { PROPOSAL_OPEN, withRequestFor } from '@/test/views'

beforeAll(async () => { await Promise.all([warmTalkPages(), warmInbox(), import('./RequestSide')]) })

const proposal = 'acme:app:r-20261124-113000-c3d4'
const question = 'acme:app:r-20261124-110000-a1b2'
const address = (key: string) => '/talk?request=' + encodeURIComponent(key)
const title = 'Add a second frontend agent'
const panel = () => screen.findByRole('complementary', { name: title })

async function confirm() {
  const user = userEvent.setup()
  const side = within(await panel())
  await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
  await user.click(side.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
}

describe('one request beside a page', () => {
  it.each([409, 503])('reopens the kept receipt beside the request after response %s', async (status) => {
    const node = createTestNode()
    const client = createApiClient(async (request) => {
      if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
      const error = status === 409 ? "the team's node refused: the request does not offer this choice" : 'Try again soon.'
      return Response.json({ error }, { status, headers: { 'Retry-After': '120' } })
    })
    const { history } = renderApp({ path: address(proposal), node, client, enrolled: true })
    const user = userEvent.setup()
    const side = within(await panel())
    const action = status === 409 ? 'Decide again' : 'Retry'
    await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
    await user.click(side.getByRole('button', { name: 'Decide with “Approve”' }))
    await side.findByRole('button', { name: action })
    await user.click(side.getByRole('button', { name: 'Close the request' }))
    await waitFor(() => expect(screen.queryByRole('complementary', { name: title })).not.toBeInTheDocument())
    await act(async () => history.replace(address(proposal)))
    const opened = within(await panel())
    expect(await opened.findByRole('button', { name: action })).toBeVisible()
    expect(opened.getByRole('link', { name: 'Open in inbox' })).toHaveAttribute('href', PROPOSAL_OPEN)
  })

  it('shows the section heading beside its drafted comment before sending', async () => {
    window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([[proposal, { text: 'Add the budget.', choice: 'approve', place: { id: 'cost', heading: 'Cost breakdown' } }]]))
    renderApp({ path: address(proposal) })
    expect(await within(await panel()).findByText('Cost breakdown')).toBeVisible()
  })

  it('shows the saved section beside the words being dictated', async () => {
    const uninstall = installRecognition({ onDevice: 'available' })
    try {
      window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([[proposal, { text: '', choice: 'approve', place: { id: 'cost', heading: 'Cost breakdown' } }]]))
      renderApp({ path: address(proposal) })
      const side = within(await panel())
      const note = await side.findByRole('textbox', { name: /^Comment/ })
      expect(note).toHaveValue('')
      expect(side.queryByText('Cost breakdown')).not.toBeInTheDocument()
      await userEvent.click(await side.findByRole('button', { name: 'Voice input' }))
      await waitFor(() => expect(FakeRecognition.all.at(-1)?.isStarted).toBe(true))
      act(() => FakeRecognition.all.at(-1)?.say({ text: 'Show the budget.', isFinal: false }))
      expect(note).toHaveValue('Show the budget.')
      expect(side.getByText('Cost breakdown')).toBeVisible()
    } finally {
      uninstall()
    }
  })

  it('shows the receipt when the team refuses an answer and offers to read the current request', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => {
      if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
      const { envelope: { body } } = await request.json() as { envelope: { body: { target: string; account: string } } }
      return Response.json({ error: `the team's node refused: no request ${body.target} waits for a decision from ${body.account}` }, { status: 409 })
    })
    renderApp({ path: address(proposal), node, client, enrolled: true })
    const user = userEvent.setup()
    const side = within(await panel())
    await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
    await user.click(side.getByRole('button', { name: 'Decide with “Approve”' }))
    expect(await side.findByText('The decision was not accepted')).toBeVisible()
    expect(side.queryByText('Decided on “Approve”')).not.toBeInTheDocument()
    await user.click(side.getByRole('button', { name: 'See the current request' }))
    expect(await side.findByRole('checkbox', { name: /Approve/ })).toBeChecked()
  })

  it('closes a direct link in place, preserving the rest of the address', async () => {
    const { history } = renderApp({ path: address(proposal) + '&lang=en' })
    const side = within(await panel())
    expect(side.getByRole('link', { name: 'Open in inbox' })).toHaveAttribute('href', PROPOSAL_OPEN)
    await userEvent.click(side.getByRole('button', { name: 'Close the request' }))
    await waitFor(() => expect(history.location.href).toBe('/talk?lang=en'))
    expect(screen.queryByRole('complementary', { name: title })).toBeNull()
  })

  it('cannot carry the confirmation over to another request reached through history', async () => {
    const { history, node } = renderApp({ path: address(proposal), confirmBefore: true })
    await confirm()
    await act(async () => history.replace(address(question)))
    await screen.findByRole('heading', { name: 'Which database should the app use in production?' })
    expect(document.querySelectorAll('.request-side')).toHaveLength(1)
    expect(screen.queryByRole('heading', { name: title })).toBeNull()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await userEvent.keyboard('{Enter}')
    expect(node.decisions()).toHaveLength(0)
  })

  it('ends a confirmation on Back and does not ask again when going forward', async () => {
    const { history, node } = renderApp({ path: '/talk', confirmBefore: true })
    await act(async () => history.push(address(proposal)))
    await confirm()
    await act(async () => history.back())
    await waitFor(() => expect(document.querySelector('.request-side')).toBeNull())
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await act(async () => history.forward())
    await panel()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(node.decisions()).toHaveLength(0)
  })

  it.each(['button', 'shortcut'] as const)('sends the displayed dictation beside a page with the %s', async (send) => {
    // Late, as a browser's answer is: the page is drawn anew before the voice has started.
    const uninstall = installRecognition({ onDevice: 'available', answersAfterMs: 50 })
    try {
      const user = userEvent.setup()
      const { node } = renderApp({ path: address(proposal), confirmBefore: false })
      const side = within(await panel())
      await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
      await user.click(await side.findByRole('button', { name: 'Voice input' }))
      await waitFor(() => expect(FakeRecognition.all.at(-1)?.isStarted).toBe(true))
      act(() => FakeRecognition.all.at(-1)?.say({ text: 'Start next week.', isFinal: false }))
      expect(side.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Start next week.')
      if (send === 'button') await user.click(side.getByRole('button', { name: 'Decide with “Approve”' }))
      else await user.keyboard('{Control>}{Enter}{/Control}')
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
      expect(node.decisions()[0]?.text).toBe('Start next week.')
    } finally {
      uninstall()
    }
  })

  describe('the key that sends', () => {
    const SEND = '{Control>}{Enter}{/Control}'

    /** The proposal beside the talk, with Approve picked and words written. */
    async function written() {
      const user = userEvent.setup()
      const { node } = renderApp({ path: address(proposal), confirmBefore: false })
      const aside = await panel()
      const side = within(aside)
      await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
      await user.type(side.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
      return { user, node, aside, side, decide: side.getByRole('button', { name: 'Decide with “Approve”' }) }
    }

    it('sends from the open request outside its box, once for a key held down', async () => {
      const { node, aside, user, side } = await written()
      await user.click(side.getByRole('heading', { name: title }))
      expect(aside).toHaveFocus()
      const pressed = vi.fn()
      side.getByRole('button', { name: 'Decide with “Approve”' }).addEventListener('click', pressed)
      fireEvent.keyDown(aside, { key: 'Enter', ctrlKey: true, repeat: true })
      expect(pressed).not.toHaveBeenCalled()
      fireEvent.keyDown(aside, { key: 'Enter', ctrlKey: true })
      expect(pressed).toHaveBeenCalledTimes(1)
      fireEvent.keyDown(aside, { key: 'Enter', ctrlKey: true, repeat: true })
      fireEvent.keyDown(aside, { key: 'Enter', ctrlKey: true })
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.decisions().map((one) => one.text)).toEqual(['Start next week.'])
    })

    it('sends nothing from the page beside', async () => {
      const { node, user, decide } = await written()
      act(() => (document.activeElement as HTMLElement).blur())
      await user.keyboard(SEND)
      const link = document.querySelector<HTMLElement>('nav a')
      expect(link).not.toBeNull()
      fireEvent.keyDown(link as HTMLElement, { key: 'Enter', ctrlKey: true })
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.decisions()).toHaveLength(0)
      expect(decide).toBeEnabled()
    })

    it('does nothing while the button cannot be pressed', async () => {
      const { node, aside, user, side } = await written()
      await user.click(side.getByRole('checkbox', { name: /Approve/ }))
      await user.clear(side.getByRole('textbox', { name: /^Comment/ }))
      expect(aside.querySelector('button[data-inbox-send]')).toBeDisabled()
      act(() => aside.focus())
      await user.keyboard(SEND)
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.decisions()).toHaveLength(0)
    })

    it('brings a button that is out of view there and sends nothing yet, except from its own box', async () => {
      const { node, aside, user, side, decide } = await written()
      const scrolled = vi.fn()
      decide.scrollIntoView = scrolled
      decide.getBoundingClientRect = () => new DOMRect(0, 900, 100, 40)
      act(() => aside.focus())
      await user.keyboard(SEND)
      expect(scrolled).toHaveBeenCalledTimes(1)
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.decisions()).toHaveLength(0)
      act(() => side.getByRole('textbox', { name: /^Comment/ }).focus())
      await user.keyboard(SEND)
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
    })
  })

  it('opens the inbox request alone even if the address names another beside it', async () => {
    renderApp({ path: PROPOSAL_OPEN + '&request=' + question })
    await screen.findByRole('heading', { name: title })
    expect(document.querySelector('.request-side')).toBeNull()
    expect(document.querySelectorAll('.inbox-item.is-request')).toHaveLength(1)
  })

  it('does not offer a decision for another member’s request', async () => {
    renderApp({ path: address('acme:app:r-20261124-120000-e5f6'), view: withRequestFor('lead') })
    const side = within(await screen.findByRole('complementary', { name: /nightly export/ }))
    expect(side.getByText(/Waiting for/)).toBeVisible()
    expect(side.queryByRole('textbox')).toBeNull()
    expect(side.queryByRole('checkbox')).toBeNull()
  })

  it('reports a missing request without substituting the first', async () => {
    renderApp({ path: address('acme:app:gone') })
    expect(await screen.findByText(/^This request is not in the inbox\./, { selector: '.framed-notice-reason' })).toBeVisible()
    expect(screen.queryByRole('heading', { name: title })).toBeNull()
  })
})
