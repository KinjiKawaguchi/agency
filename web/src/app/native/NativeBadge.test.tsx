import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openDecide } from '@/test/inboxMenus'
import { createApiClient } from '../../api/client'
import { createTestNode } from '../../test/testDevice'
import { renderApp } from '../../test/render'
import { warmInbox } from '../../test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

type Native = { platform: string; push: null; setBadge: ReturnType<typeof vi.fn> }

function installApp(): Native {
  const native: Native = { platform: 'ios', push: null, setBadge: vi.fn() }
  ;(window as unknown as { agencyNative?: unknown }).agencyNative = native
  return native
}

afterEach(() => {
  delete (window as unknown as { agencyNative?: unknown }).agencyNative
})

const counts = (native: Native): number[] => native.setBadge.mock.calls.map(([count]) => count as number)
const signature = { id: 'join', org: 'acme', receivedAt: '2026-11-24T09:00:00Z' }

describe('the app icon’s badge', () => {
  it('shows the number of requests waiting for the owner, the same number the desk’s tab shows, and never a 0 on the way', async () => {
    const native = installApp()
    renderApp()
    await waitFor(() => expect(counts(native)).toContain(3))
    expect(screen.getByRole('link', { name: /Inbox/ }).parentElement).toHaveTextContent('3')
    expect(counts(native).every((count) => count === 3)).toBe(true)
  })

  it('includes a pending signature in both counts', async () => {
    const native = installApp()
    const node = createTestNode({ rootChanges: [signature] })
    renderApp({ node, enrolled: true })
    await waitFor(() => expect(counts(native)).toContain(4))
    expect(screen.getByRole('link', { name: 'Inbox, 4 waiting for you' }).parentElement).toHaveTextContent('4')
    expect(new Set(counts(native))).toEqual(new Set([4]))
  })

  it('does not count what waits on someone else', async () => {
    const native = installApp()
    const { withRequestFor } = await import('../../test/views')
    renderApp({ view: withRequestFor('frontend') })
    await screen.findByRole('listbox', { name: 'Inbox' })
    await waitFor(() => expect(counts(native).length).toBeGreaterThan(0))
    expect(new Set(counts(native))).toEqual(new Set([3]))
  })

  it('counts what the node lists as the owner’s, not what `to` seems to say', async () => {
    const native = installApp()
    const node = createTestNode()
    const real = createApiClient((request) => node.handle(request))
    // The node lists one request fewer as the viewer's, as it would for a request it does not map to them.
    const client = {
      ...real,
      teamSnapshot: async (org: string, team: string) => {
        const snapshot = await real.teamSnapshot(org, team)
        return team === 'app' ? { ...snapshot, mine: (snapshot.mine ?? []).slice(1) } : snapshot
      },
    }
    renderApp({ node, client, enrolled: true })
    await waitFor(() => expect(counts(native)).toContain(2))
    expect(screen.getByRole('link', { name: /Inbox/ }).parentElement).toHaveTextContent('2')
    expect(counts(native).every((count) => count === 2)).toBe(true)
  })

  it('goes down when a decision is made', async () => {
    const user = userEvent.setup()
    const native = installApp()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await waitFor(() => expect(counts(native).at(-1)).toBe(2), { timeout: 5000 })
  })

  it('says nothing while the owner’s requests are not known: the node cannot be reached', async () => {
    const native = installApp()
    renderApp({ failWith: 500 })
    await screen.findByText('The node could not answer just now. Try again in a moment.')
    expect(native.setBadge).not.toHaveBeenCalled()
  })

  it('says nothing when a signature is known and a team cannot be read', async () => {
    const native = installApp()
    const node = createTestNode({ rootChanges: [signature] })
    const client = createApiClient((request) =>
      request.url.includes('/teams/site/view') ? Promise.resolve(new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } })) : node.handle(request),
    )
    renderApp({ node, client, enrolled: true })
    // The team is said in its own place in the inbox, with why it could not be read.
    await screen.findByText(/The node could not answer just now\. Try again in a moment\./)
    expect(native.setBadge).not.toHaveBeenCalled()
  })

  it('says nothing once the sign-in expired, and leaves the last number as it was', async () => {
    const native = installApp()
    const node = createTestNode()
    let isExpired = false
    const client = createApiClient(
      // A call that follows Access's redirect fails as a network error; the one that asks without following it gets the redirect.
      (request) => {
        if (!isExpired) return node.handle(request)
        return request.redirect === 'manual' ? Promise.resolve(new Response(null, { status: 302, headers: { location: 'https://login.example.test/' } })) : Promise.reject(new TypeError('Failed to fetch'))
      },
      { hostname: () => 'agency.example.test', isOnline: () => true },
      { confirmAfterMs: 0 },
    )
    renderApp({ node, client, enrolled: true })
    await waitFor(() => expect(counts(native)).toContain(3))
    const before = native.setBadge.mock.calls.length
    isExpired = true
    window.dispatchEvent(new Event('visibilitychange'))
    await screen.findByText('Your sign-in expired. Reload to sign in again.')
    expect(native.setBadge.mock.calls.length).toBe(before)
  })

  it('does nothing in a browser', async () => {
    renderApp()
    expect(await screen.findByRole('option', { name: /Add a second frontend agent/ })).toBeInTheDocument()
  })
})
