import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { openComments, openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())
beforeEach(() => playPopovers())
afterEach(() => vi.useRealTimers())

const PROPOSAL = 'Add a second frontend agent'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const QUESTION = 'Which database should the app use in production?'
const path = `/desk?item=acme:app:${PROPOSAL_ID}`
const OFFERED = { requestHolds: true }

const button = () => screen.findByRole('button', { name: 'Put off' })
const heading = (name: string) => screen.findByRole('heading', { level: 2, name })
const menu = () => screen.findByRole('dialog', { name: 'When it comes back' })

/** Presses the button, and opens what it names as the browser does. */
async function press(user: ReturnType<typeof userEvent.setup>): Promise<void> {
  const one = await button()
  await user.click(one)
  act(() => document.getElementById(one.getAttribute('popovertarget') ?? '')?.showPopover())
}

async function choose(user: ReturnType<typeof userEvent.setup>, choice: RegExp): Promise<void> {
  await press(user)
  await user.click(await within(await menu()).findByRole('button', { name: choice }))
}

describe('putting the open request off', () => {
  it('offers the times with the moment each means, and tells the node the one that is chosen', async () => {
    const user = userEvent.setup()
    const node = createTestNode(OFFERED)
    renderApp({ path, node })
    await press(user)
    const times = within(await menu())
    expect(await times.findByRole('button', { name: /^In 3 hours(today|tomorrow) \d/ })).toBeInTheDocument()
    expect(times.getByRole('button', { name: /^Tomorrow morningtomorrow 9:00/ })).toBeInTheDocument()
    expect(times.getByRole('button', { name: 'No time' })).toBeInTheDocument()
    expect(node.heldRequests()).toEqual({})
    await user.click(times.getByRole('button', { name: /^Tomorrow morning/ }))
    await waitFor(() => expect(node.heldRequests()).toEqual({ [PROPOSAL_ID]: { at: expect.any(String), until: expect.stringMatching(/^\d{4}-\d\d-\d\dT\d\d:00:00Z$/) } }))
    const until = new Date(node.heldRequests()[PROPOSAL_ID]?.until as string)
    expect(until.getHours()).toBe(9)
    expect(await screen.findByText(/^Put off until tomorrow 9:00/)).toBeInTheDocument()
  })

  it('says what its author sees of it, behind the mark', async () => {
    const user = userEvent.setup()
    renderApp({ path, node: createTestNode(OFFERED) })
    await press(user)
    expect(await within(await menu()).findByText('The agent that sent it sees only when the hold ends, never why. Holds stay private on another node.')).toBeInTheDocument()
  })

  it('keeps it open with no time, no longer offers to put it off, and lets it be answered as it is', async () => {
    const user = userEvent.setup()
    const node = createTestNode(OFFERED)
    renderApp({ path, node })
    await choose(user, /^No time$/)
    expect(await screen.findByText('Put off')).toBeInTheDocument()
    expect(node.heldRequests()[PROPOSAL_ID]).toEqual({ at: expect.any(String) })
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Put off' })).not.toBeInTheDocument()
    await openDecide()
    expect(screen.getByRole('checkbox', { name: /Approve/ })).toBeInTheDocument()
  })

  it('takes it back at once, and offers to put it off again', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ ...OFFERED, held: { [PROPOSAL_ID]: { at: '2026-11-24T11:00:00Z' } } })
    renderApp({ path, node })
    await user.click(await screen.findByRole('button', { name: 'Take it back now' }))
    expect(await button()).toBeInTheDocument()
    expect(node.heldRequests()).toEqual({})
    expect(screen.queryByRole('button', { name: 'Take it back now' })).not.toBeInTheDocument()
  })

  it('goes on to the next request that waits, and never to another that is held', async () => {
    const user = userEvent.setup()
    const others = sampleTeamView.requests.filter((one) => one.id !== PROPOSAL_ID && one.title !== QUESTION).map((one) => [one.id, { at: '2026-11-24T11:00:00Z' }])
    renderApp({ path, node: createTestNode({ ...OFFERED, held: Object.fromEntries([[PROPOSAL_ID, { at: '2026-11-24T11:00:00Z' }], ...others]) }) })
    await user.click(await screen.findByRole('button', { name: 'Next request' }))
    expect(await heading(QUESTION)).toBeInTheDocument()
  })

  it('has no way on where nothing waits', async () => {
    const held = Object.fromEntries(sampleTeamView.requests.map((one) => [one.id, { at: '2026-11-24T11:00:00Z' }]))
    renderApp({ path, node: createTestNode({ ...OFFERED, view: sampleTeamView, held }) })
    expect(await screen.findByRole('button', { name: 'Take it back now' })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Next request' })).not.toBeInTheDocument())
  })

  it('says why where the node refuses, and the request stays where it is', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ ...OFFERED, refuseHoldsWith: 'You hold 200 requests of this team already.' })
    renderApp({ path, node })
    await choose(user, /^No time$/)
    expect(await screen.findByText(/^The request was not put off\..*You hold 200 requests of this team already\./)).toBeInTheDocument()
    expect(await button()).toBeInTheDocument()
    expect(node.heldRequests()).toEqual({})
  })

  it.each([
    ['a node that lists neither', {}],
    ['a request another member decides', { ...OFFERED, view: { ...sampleTeamView, requests: sampleTeamView.requests.map((one) => ({ ...one, to: 'bob' })) } }],
  ])('is not offered toward %s', async (_, options) => {
    renderApp({ path, node: createTestNode(options) })
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    await refreshQueries()
    expect(screen.queryByRole('button', { name: 'Put off' })).not.toBeInTheDocument()
  })
})

describe('a reply to a request in talk', () => {
  const REPLY = '2026-11-24T12:00:00Z'
  const view = { ...sampleTeamView, requests: sampleTeamView.requests.map((one) => (one.id === PROPOSAL_ID ? { ...one, thread: [{ from: 'lead', text: 'It is cheaper.', at: REPLY }] } : one)) }
  const nodeWith = (isUnread: boolean) => createTestNode({ ...OFFERED, view, inTalk: { [PROPOSAL_ID]: { repliedAt: REPLY, isUnread } } })
  const pass = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

  it('counts as seen once the comments have been open for a moment, and is marked once', async () => {
    const node = nodeWith(true)
    renderApp({ path, node })
    await heading(PROPOSAL)
    await pass(1400)
    expect(node.seenThreads()).toEqual([])
    await openComments()
    await waitFor(() => expect(node.seenThreads()).toEqual([{ request: PROPOSAL_ID, upTo: expect.any(String) }]), { timeout: 3000 })
    await refreshQueries()
    await pass(1400)
    expect(node.seenThreads()).toHaveLength(1)
  })

  it('is not marked again where it was seen, nor where the comments are closed before the moment is over', async () => {
    const user = userEvent.setup()
    const seen = nodeWith(false)
    const { unmount } = renderApp({ path, node: seen })
    await heading(PROPOSAL)
    await openComments()
    await pass(1400)
    expect(seen.seenThreads()).toEqual([])
    unmount()
    const short = nodeWith(true)
    renderApp({ path, node: short })
    await heading(PROPOSAL)
    await openComments()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    await pass(1400)
    expect(short.seenThreads()).toEqual([])
  })
})
