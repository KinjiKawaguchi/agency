import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { handled, openDecide } from '@/test/inboxMenus'
import { createTestNode } from '../test/testDevice'
import { loadOutbox } from '../outbox/storage'
import { refreshQueries, renderApp } from '../test/render'
import { warmInbox } from '../test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const AWAY = { hostname: () => 'agency.example.test', isOnline: () => true }

/** A client whose calls fail the way a redirect to another origin does, while `state.isExpired` is set. */
function clientWithSignIn(page = AWAY) {
  const node = createTestNode()
  const state = { isExpired: false, expireOnAnswer: false }
  // A call that follows the redirect to another origin fails as a network error; the one that asks without following it gets the redirect.
  const client = createApiClient(
    (request) => {
      if (state.expireOnAnswer && request.method === 'POST' && request.url.endsWith('/envelopes')) {
        state.expireOnAnswer = false
        state.isExpired = true
      }
      if (!state.isExpired) return node.handle(request)
      return request.redirect === 'manual' ? Promise.resolve(new Response(null, { status: 302, headers: { location: 'https://login.example.test/' } })) : Promise.reject(new TypeError('Failed to fetch'))
    },
    page,
    { confirmAfterMs: 0 },
  )
  return { client, state, node }
}

const EXPIRED = 'Your sign-in expired. Reload to sign in again.'

describe('an expired sign-in', () => {
  it('says so, with a way to reload, instead of saying the node cannot be reached', async () => {
    const { client, state } = clientWithSignIn()
    state.isExpired = true
    renderApp({ client })
    const reload = await screen.findByRole('button', { name: 'Sign in' })
    expect(reload.closest('[role="alert"]')).toHaveTextContent(EXPIRED)
    expect(screen.queryByText(/Could not reach the node/)).not.toBeInTheDocument()
  })

  it('keeps the last open request when a fresh team read needs sign-in', async () => {
    const { client, state, node } = clientWithSignIn()
    renderApp({ path: PROPOSAL_OPEN, client, node, enrolled: true })
    const title = 'Add a second frontend agent'
    expect(await screen.findByRole('article', { name: title })).toBeVisible()
    state.isExpired = true
    await refreshQueries(['team', 'acme', 'app'])
    expect(await screen.findByRole('button', { name: 'Sign in' })).toBeVisible()
    expect(screen.getByRole('article', { name: title })).toBeVisible()
    expect(screen.queryByText('This request is not in the inbox')).not.toBeInTheDocument()
  })

  it('shows only the sign-in notice in place of an open request it could not read on reload', async () => {
    const { client, state } = clientWithSignIn()
    state.isExpired = true
    renderApp({ path: PROPOSAL_OPEN, client })
    expect(await screen.findByRole('button', { name: 'Sign in' })).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Back to the Inbox' })).not.toBeInTheDocument()
    expect(screen.getAllByRole('alert')).toHaveLength(1)
  })

  it('tells the installed app’s worker to forget the files it kept', async () => {
    const posted: unknown[] = []
    Object.defineProperty(navigator, 'serviceWorker', { configurable: true, value: { controller: { postMessage: (message: unknown) => posted.push(message) } } })
    try {
      const { client, state } = clientWithSignIn()
      state.isExpired = true
      renderApp({ client })
      await screen.findByRole('button', { name: 'Sign in' })
      expect(posted.length).toBeGreaterThan(0)
      expect(posted.every((message) => JSON.stringify(message) === JSON.stringify({ type: 'signed-out' }))).toBe(true)
    } finally {
      Reflect.deleteProperty(navigator, 'serviceWorker')
    }
  })

  it('keeps the decision while the sign-in is gone, tells the viewer so, and sends it when a call works again', async () => {
    const user = userEvent.setup()
    const { client, state, node } = clientWithSignIn()
    renderApp({ path: PROPOSAL_OPEN, client, node, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    state.expireOnAnswer = true
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    expect(await screen.findAllByText(EXPIRED)).not.toHaveLength(0)
    // Nothing is lost: it is among what was handled as made, and nothing says it could not be sent.
    expect(await within(await handled()).findByText('Add a second frontend agent')).toBeInTheDocument()
    expect(document.querySelector('.is-kept.is-failed')).toBeNull()
    expect(node.decisions()).toHaveLength(0)
    state.isExpired = false
    window.dispatchEvent(new Event('visibilitychange'))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
  })

  it('goes away once a call works again', async () => {
    const { client, state } = clientWithSignIn()
    state.isExpired = true
    renderApp({ client })
    expect(await screen.findByRole('button', { name: 'Sign in' })).toBeInTheDocument()
    state.isExpired = false
    window.dispatchEvent(new Event('visibilitychange'))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Sign in' })).not.toBeInTheDocument())
    expect(await screen.findByRole('option', { name: /Add a second frontend agent/ })).toBeInTheDocument()
  })

  it('is not claimed for a page on this machine, where the node is simply down', async () => {
    const { client, state } = clientWithSignIn({ hostname: () => 'localhost', isOnline: () => true })
    state.isExpired = true
    renderApp({ client })
    expect(await screen.findByText('Cannot connect to the home node.')).toBeInTheDocument()
    expect(screen.queryByText(EXPIRED)).not.toBeInTheDocument()
  })

  it('never shows the notice when the connection drops for a moment and comes back, though the page reads on through it', async () => {
    const node = createTestNode()
    let isUp = false
    const client = createApiClient((request) => (isUp ? node.handle(request) : Promise.reject(new TypeError('Failed to fetch'))), AWAY, { confirmAfterMs: 100 })
    const told: string[] = []
    client.onSession((state) => told.push(state))
    renderApp({ client })
    await new Promise((resolve) => setTimeout(resolve, 20))
    isUp = true
    expect(await screen.findByRole('option', { name: /Add a second frontend agent/ })).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(told).not.toContain('expired')
    expect(screen.queryByRole('button', { name: 'Sign in' })).not.toBeInTheDocument()
  })
})
