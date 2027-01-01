import { act, renderHook, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { TEAM_KEY } from '@/api/queries'
import { loadOutbox, useOutbox, type Outbox } from '@/entities/outbox'
import { openDecide } from '@/test/inboxMenus'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'

// The outbox learns from a read of its own who the viewer is, and only then which kept answers are theirs. The page may know the viewer first. Here that read of the outbox is
// held back, while the teams and their requests are read as ever.
const outboxRead = vi.hoisted(() => {
  let isHeld = false
  let isAbove = (): boolean => false
  const listeners = new Set<() => void>()
  return {
    isHeld: () => isHeld,
    /** Whether the component that asks stands above the outbox, as the one that provides it does; the pages stand under it. */
    useIsAbove: () => isAbove(),
    isAboveIf: (rule: () => boolean) => {
      isAbove = rule
    },
    hold: (next: boolean) => {
      isHeld = next
      listeners.forEach((listener) => listener())
    },
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
})
vi.mock('@/shared/reading', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/shared/reading')>()
  const { useSyncExternalStore } = await import('react')
  const useRead: typeof actual.useRead = (options, holes) => {
    const isHeld = useSyncExternalStore(outboxRead.subscribe, outboxRead.isHeld)
    const isAbove = outboxRead.useIsAbove()
    const reading = actual.useRead(options, holes)
    return isHeld && isAbove && options.queryKey[0] === 'me' ? actual.loading() : reading
  }
  return { ...actual, useRead }
})

const TITLE = 'Add a second frontend agent'
const NOTE = 'Keep this answer.'
const KEY = 'acme:app:r-20261124-113000-c3d4'

beforeAll(async () => {
  // Outside of its provider there is one outbox that holds nothing: a component that is given it stands above the real one.
  const none: Outbox = renderHook(() => useOutbox()).result.current
  outboxRead.isAboveIf(() => useOutbox() === none)
  await warmInbox()
})
afterEach(() => outboxRead.hold(false))

/** Leaves the page with an answer that the node has not taken: the sign-in was refused, so it stays in the browser. */
async function leaveWithKeptAnswer() {
  const node = createTestNode()
  const user = userEvent.setup()
  const held: { until?: Promise<void> } = {}
  const client = createApiClient((request) => request.method === 'POST' && request.url.endsWith('/envelopes')
    ? Promise.resolve(held.until).then(() => Response.json({ error: 'sign in again: this sign-in was made with a key the provider does not publish' }, { status: 401 }))
    : node.handle(request))
  const { unmount } = renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), NOTE)
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByRole('button', { name: 'Sign in' })
  unmount()
  expect(loadOutbox()).toHaveLength(1)
  return { node, client, held }
}

/** Until every team was read and the page had the time to draw what it makes of them. */
async function teamsRead() {
  await waitFor(() => {
    const reads = currentQueryClient().getQueryCache().findAll({ queryKey: TEAM_KEY })
    expect(reads.length).toBeGreaterThan(0)
    expect(reads.every((read) => read.state.status === 'success')).toBe(true)
  })
  await act(() => new Promise((done) => setTimeout(done, 100)))
}

describe('a request with an answer that this browser keeps, after the page is loaded again', () => {
  it.each([
    ['open in the inbox', PROPOSAL_OPEN],
    ['open beside another page', `/talk?request=${encodeURIComponent(KEY)}`],
  ])('is not offered for a decision before the kept answers are known, %s', async (_where, path) => {
    const { node, client } = await leaveWithKeptAnswer()
    outboxRead.hold(true)
    renderApp({ path, node, client, enrolled: true })
    await teamsRead()
    expect(screen.queryAllByText(TITLE)).toEqual([])
    expect(screen.queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
    act(() => outboxRead.hold(false))
    await waitFor(() => expect(screen.getAllByText(NOTE).some((one) => one.closest('article, aside') !== null)).toBe(true))
    expect(screen.queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
  })

  it('is neither listed nor counted before the kept answers are known', async () => {
    const { node, client } = await leaveWithKeptAnswer()
    outboxRead.hold(true)
    renderApp({ path: '/desk', node, client, enrolled: true })
    await teamsRead()
    const count = () => document.querySelector('.nav-count:not(.skeleton-count)')
    expect(screen.queryAllByText(TITLE)).toEqual([])
    expect(count()).toBeNull()
    act(() => outboxRead.hold(false))
    await waitFor(() => expect(count()).not.toBeNull())
    const list = within(screen.getByRole('main'))
    expect((await list.findAllByRole('option')).length).toBeGreaterThan(0)
    expect(list.queryByRole('option', { name: new RegExp(TITLE) })).not.toBeInTheDocument()
  })

  it('keeps its card, with the words in it, as the sign-in turns out to have ended', async () => {
    const { node, client, held } = await leaveWithKeptAnswer()
    let refuse = (): void => undefined
    held.until = new Promise((done) => {
      refuse = done
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    const card = within(await screen.findByRole('article', { name: TITLE }))
    const words = card.getByText(NOTE)
    expect(card.getByText('The delivery result is still unknown.')).toBeVisible()
    expect(words.closest('.sent-card')).not.toHaveClass('is-held-up')
    act(() => refuse())
    // This node refuses only what is sent, so the page tries again after each read that it answers, and the reason goes and comes back.
    await waitFor(() => expect(card.getByText('Your sign-in expired. Sign in again and this decision is sent.').closest('.sent-card')).toHaveClass('is-held-up'))
    expect(card.getByText(NOTE)).toBe(words)
    expect(words).toBeVisible()
  })
})
