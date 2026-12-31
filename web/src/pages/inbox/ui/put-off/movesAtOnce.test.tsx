/** A request moves as it is put off, taken back or commented on, and not once the node has answered: with a node that answers late, refuses, is not reached, or loses its answer. */
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { TEAM_KEY } from '@/api/queries'
import { sampleTeamView } from '@/api/teamview'
import { loadOutbox } from '@/entities/outbox'
import { heldWrites, REFUSED_WITH } from '@/test/heldWrites'
import { openComments, openFailedAnswer } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { currentQueryClient, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { groups } from '../list/groups'

beforeAll(async () => {
  await warmInbox()
  await groups.load()
})
beforeEach(() => playPopovers())
afterEach(() => window.localStorage.clear())

const PROPOSAL = 'Add a second frontend agent'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const QUESTION = 'Which database should the app use in production?'
const QUESTION_ID = 'r-20261124-110000-a1b2'
const AT = '2026-11-24T11:00:00Z'
const openAt = (id: string) => `/desk?item=acme:app:${id}`

type NodeOptions = Parameters<typeof createTestNode>[0]
type User = ReturnType<typeof userEvent.setup>

/** The app on a node whose writes wait for the test. Three requests wait for the viewer, less those the options move. */
function start(options: NodeOptions = {}, path = openAt(PROPOSAL_ID)) {
  const node = createTestNode({ requestHolds: true, ...options })
  const line = heldWrites(node)
  const app = renderApp({ path, node, client: line.client, enrolled: true })
  return { ...line, node, app, user: userEvent.setup() }
}

const inbox = () => screen.findByRole('heading', { level: 1, name: 'Inbox' })
/** What the inbox counts, and what the menu does. */
const expectCount = async (count: number): Promise<void> => {
  await waitFor(async () => expect(await inbox()).toHaveAccessibleDescription(`${count} waiting for you`))
  expect(within(screen.getByRole('navigation', { name: 'Main menu' })).getByRole('link', { name: `Inbox, ${count} waiting for you` })).toBeInTheDocument()
}
const rowsIn = (name: string): string[] => {
  const box = screen.queryByRole('listbox', { name })
  return box === null ? [] : within(box).queryAllByRole('option').map((row) => row.querySelector('.inbox-title')?.textContent ?? '')
}
const isWaiting = (title: string): boolean => rowsIn('Inbox').includes(title)
const unfold = async (user: User, name: RegExp): Promise<void> => {
  const head = await screen.findByRole('button', { name })
  if (head.getAttribute('aria-expanded') === 'false') await user.click(head)
}
/** Every team is read again, and what was read is drawn (the page hears of a reading just after it ends). */
async function readAgain(): Promise<void> {
  await refreshQueries()
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
}
const held = () => screen.queryByRole('button', { name: 'Take it back now' })

/** Puts off with no time by a clock button: the one in the head of the open request, or the one on a row. */
async function putOff(user: User, name: string | RegExp = 'Put off'): Promise<void> {
  const button = await screen.findByRole('button', { name })
  await user.click(button)
  act(() => document.getElementById(button.getAttribute('popovertarget') ?? '')?.showPopover())
  await user.click(await screen.findByRole('button', { name: 'No time' }))
}

async function comment(user: User, text: string, title = PROPOSAL): Promise<void> {
  await user.type((await openComments(title)).getByRole('textbox', { name: 'Comment' }), text)
  await user.click(screen.getByRole('button', { name: 'Send a comment' }))
  await waitFor(() => expect(loadOutbox().length).toBeGreaterThan(0))
}

describe('putting a request off', () => {
  it('moves it to those put off, and off both counts, before the node has answered; the answer changes nothing', async () => {
    const { user, node, sent, end } = start()
    await expectCount(3)
    await putOff(user)
    expect(held()).toBeInTheDocument()
    expect(node.heldRequests()).toEqual({})
    expect(rowsIn('On hold')).toEqual([PROPOSAL])
    expect(isWaiting(PROPOSAL)).toBe(false)
    await expectCount(2)
    await end('taken')
    expect(sent()).toEqual(['POST hold'])
    expect(node.heldRequests()).toHaveProperty([PROPOSAL_ID])
    expect(rowsIn('On hold')).toEqual([PROPOSAL])
    await expectCount(2)
  })

  it.each([
    ['refuses it', 'refused' as const, new RegExp(`^The request was not put off\\..*${REFUSED_WITH.replace('.', '\\.')}`)],
    ['cannot be reached', 'unreached' as const, /^The request was not put off\./],
  ])('brings it back to its place, and says so, where the node %s', async (_, how, words) => {
    const { user, node, end } = start()
    await expectCount(3)
    const before = rowsIn('Inbox')
    await putOff(user)
    await expectCount(2)
    expect(screen.queryByText(/^The request was not put off/)).not.toBeInTheDocument()
    await end(how)
    expect(await screen.findByText(words)).toBeInTheDocument()
    expect(held()).not.toBeInTheDocument()
    expect(rowsIn('Inbox')).toEqual(before)
    expect(screen.queryByRole('button', { name: /^On hold/ })).not.toBeInTheDocument()
    await expectCount(3)
    expect(node.heldRequests()).toEqual({})
    // It never left the node's list, so its return is no new request.
    expect(document.querySelector('.toasts')?.children).toHaveLength(1)
    expect(await screen.findByRole('button', { name: 'Put off' })).toBeEnabled()
  })

  it('leaves it moved, with nothing said, while a node does not answer, however often its team is read', async () => {
    const { user } = start()
    await putOff(user)
    await readAgain()
    await readAgain()
    expect(held()).toBeInTheDocument()
    await expectCount(2)
    expect(document.querySelector('.toasts')?.children).toHaveLength(0)
  })

  it('works from its row, which leaves with its button: the failure is still told, and the focus goes to the next row', async () => {
    const { user, end } = start({}, '/desk')
    await expectCount(3)
    const rows = rowsIn('Inbox')
    const beside = rows[rows.indexOf(PROPOSAL) + 1] ?? rows[rows.indexOf(PROPOSAL) - 1]
    /** The title of the row that has the focus; none where anything else has it. */
    const focused = () => document.activeElement?.closest('[role=option]')?.querySelector('.inbox-title')?.textContent
    await putOff(user, `Put off ${PROPOSAL}`)
    expect(isWaiting(PROPOSAL)).toBe(false)
    expect(focused()).toBe(beside)
    await end('refused')
    expect(await screen.findByText(/^The request was not put off\./)).toBeInTheDocument()
    expect(isWaiting(PROPOSAL)).toBe(true)
    expect(focused()).toBe(beside)
  })

  it('sends one write for two presses in the same moment, to put off and to take back', async () => {
    const { user, sent, end } = start()
    const button = await screen.findByRole('button', { name: 'Put off' })
    await user.click(button)
    act(() => document.getElementById(button.getAttribute('popovertarget') ?? '')?.showPopover())
    const twice = (one: HTMLElement): void =>
      act(() => {
        one.click()
        one.click()
      })
    twice(await screen.findByRole('button', { name: 'No time' }))
    await waitFor(() => expect(sent()).toHaveLength(1))
    await end('taken')
    expect(sent()).toEqual(['POST hold'])
    twice(await screen.findByRole('button', { name: 'Take it back now' }))
    await waitFor(() => expect(sent()).toHaveLength(2))
    await end('taken')
    expect(sent()).toEqual(['POST hold', 'DELETE hold'])
  })

  it('leaves the focus on what takes it back, and gives it to the button that puts it off again', async () => {
    const { user } = start()
    await putOff(user)
    expect(held()).toHaveFocus()
    await user.keyboard('{Enter}')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Put off' })).toHaveFocus())
  })

  it('shows it put off again once it is read, where the node had taken it and only its answer was lost', async () => {
    const { user, end, holdReadings, letReadingsGo } = start()
    await putOff(user)
    holdReadings()
    await end('answerLost')
    expect(await screen.findByText(/^The request was not put off\./)).toBeInTheDocument()
    await expectCount(3)
    await letReadingsGo()
    expect(held()).toBeInTheDocument()
    await expectCount(2)
  })
})

describe('taking a request back', () => {
  const withHeld = { held: { [PROPOSAL_ID]: { at: AT } } }
  const takeBack = async (user: User) => user.click(await screen.findByRole('button', { name: 'Take it back now' }))

  it('has it wait again, in both counts, before the node has answered', async () => {
    const { user, node, sent, end } = start(withHeld)
    await expectCount(2)
    await takeBack(user)
    expect(held()).not.toBeInTheDocument()
    expect(isWaiting(PROPOSAL)).toBe(true)
    expect(node.heldRequests()).toHaveProperty([PROPOSAL_ID])
    await expectCount(3)
    await end('taken')
    expect(sent()).toEqual(['DELETE hold'])
    expect(node.heldRequests()).toEqual({})
    await expectCount(3)
  })

  it.each(['refused', 'unreached'] as const)('puts it back among those put off, and says so, where the write is %s', async (how) => {
    const { user, end } = start(withHeld)
    await takeBack(user)
    await expectCount(3)
    await end(how)
    expect(await screen.findByText(/^The request was not taken back\./)).toBeInTheDocument()
    expect(held()).toBeEnabled()
    await expectCount(2)
    expect(document.querySelector('.toasts')?.children).toHaveLength(1)
  })

  it('takes back what the node has not answered yet: the second write waits for the first, and the request waits all the while', async () => {
    const { user, node, sent, end } = start()
    await putOff(user)
    await takeBack(user)
    await expectCount(3)
    expect(sent()).toEqual(['POST hold'])
    await end('taken')
    // The node holds it at this moment, and its team was read since: nothing of that is shown.
    expect(node.heldRequests()).toHaveProperty([PROPOSAL_ID])
    expect(held()).not.toBeInTheDocument()
    await expectCount(3)
    expect(sent()).toEqual(['POST hold', 'DELETE hold'])
    await end('taken')
    expect(node.heldRequests()).toEqual({})
    await expectCount(3)
  })

  it('leaves it put off where only the taking back is refused', async () => {
    const { user, end } = start()
    await putOff(user)
    await takeBack(user)
    await end('taken')
    await end('refused')
    expect(await screen.findByText(/^The request was not taken back\./)).toBeInTheDocument()
    expect(held()).toBeInTheDocument()
    await expectCount(2)
  })
})

describe('a reading of the team beside a write', () => {
  it('does not bring the request back when it began before the write, whether it ends before the answer or after', async () => {
    const { user, end, holdReadings, letReadingsGo } = start()
    await expectCount(3)
    holdReadings()
    act(() => void currentQueryClient().refetchQueries({ queryKey: TEAM_KEY }))
    await putOff(user)
    await letReadingsGo()
    expect(held()).toBeInTheDocument()
    await expectCount(2)
    // The reading that the answer sets off is on its way: until it is there, the page has the one from before the write.
    holdReadings()
    await end('taken')
    expect(held()).toBeInTheDocument()
    await expectCount(2)
    await letReadingsGo()
    expect(held()).toBeInTheDocument()
    await expectCount(2)
  })

  it('is the truth when it began after the node took the write, though it says otherwise', async () => {
    const { user, node, end } = start()
    await putOff(user)
    await end('taken')
    await expectCount(2)
    // Another device takes it back.
    const token = document.querySelector('meta[name="agency-token"]')?.getAttribute('content') ?? ''
    await node.handle(new Request(`http://mock.local/api/orgs/acme/teams/app/requests/${PROPOSAL_ID}/hold`, { method: 'DELETE', headers: { 'x-agency-token': token } }))
    expect(node.heldRequests()).toEqual({})
    await readAgain()
    expect(held()).not.toBeInTheDocument()
    await expectCount(3)
  })
})

describe('commenting on a request with options', () => {
  it('moves it to those in talk, and off both counts, while the outbox sends it; the node then says the same', async () => {
    const { user, node, end } = start()
    await expectCount(3)
    await comment(user, 'Which date?')
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    expect(node.decisions()).toEqual([])
    await expectCount(2)
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    await end('taken')
    expect(loadOutbox()).toEqual([])
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await expectCount(2)
  })

  it('leaves it among what waits where the node refuses the comment, which is listed as not sent', async () => {
    const { user, end } = start()
    await comment(user, 'Which date?')
    await expectCount(2)
    await end('refused')
    expect(loadOutbox()[0]?.phase).toBe('failed')
    expect(isWaiting(PROPOSAL)).toBe(true)
    expect(screen.queryByRole('button', { name: /^In talk/ })).not.toBeInTheDocument()
    expect(await openFailedAnswer(PROPOSAL)).toHaveTextContent(REFUSED_WITH)
    // The request, and the comment that did not go.
    await expectCount(4)
  })

  it('keeps it in talk while the node cannot be reached and the comment is tried again, over a reload too', async () => {
    const { user, node, end, app } = start()
    await comment(user, 'Which date?')
    await end('unreached')
    expect(loadOutbox()[0]?.phase).toBe('retrying')
    await expectCount(2)
    app.unmount()
    renderApp({ path: '/desk', node, client: heldWrites(node).client, enrolled: true })
    await unfold(user, /^In talk/)
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await expectCount(2)
  })

  it('stays in talk where the node took it and the team could not be read since: what the page has is from before', async () => {
    const { user, end, failReadings } = start()
    await comment(user, 'Which date?')
    failReadings()
    await end('taken')
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    expect(loadOutbox()).toEqual([])
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await expectCount(2)
  })

  it('takes it off its hold', async () => {
    const { user, node, end } = start({ held: { [PROPOSAL_ID]: { at: AT } } })
    await expectCount(2)
    await comment(user, 'Which date?')
    expect(held()).not.toBeInTheDocument()
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await end('taken')
    expect(node.heldRequests()).toEqual({})
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
  })

  it('leaves no new reply on one that was in talk already, since the comment comes after it', async () => {
    const view = { ...sampleTeamView, requests: sampleTeamView.requests.map((one) => (one.id === PROPOSAL_ID ? { ...one, thread: [{ from: 'lead', text: 'It is cheaper.', at: AT }] } : one)) }
    const { user, end } = start({ view, inTalk: { [PROPOSAL_ID]: { repliedAt: AT, isUnread: true } } })
    const row = async () => within(await screen.findByRole('listbox', { name: 'In talk' })).getByRole('option')
    expect(await row()).toHaveTextContent('New reply')
    await comment(user, 'Which date?')
    expect(await row()).toHaveTextContent('Waiting for a reply')
    await end('refused')
    expect(await row()).toHaveTextContent('New reply')
  })

  it('stays in talk while the node has the comment queued for the team’s own node, and until the team is read after that', async () => {
    const { user, end } = start({ outcome: 'queued' })
    await comment(user, 'Which date?')
    await end('taken')
    expect(loadOutbox()).toEqual([])
    await readAgain()
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await expectCount(2)
  })

  it('moves nothing toward a node that does not tell the groups apart', async () => {
    const { user } = start({ requestHolds: false })
    await comment(user, 'Which date?')
    expect(isWaiting(PROPOSAL)).toBe(true)
    await expectCount(3)
  })
})

describe('two of them one after another', () => {
  it('moves one off its row and the other by a comment, and each ends on its own', async () => {
    const { user, node, sent, end } = start({}, openAt(PROPOSAL_ID))
    await expectCount(3)
    await putOff(user, `Put off ${QUESTION}`)
    await comment(user, 'Which date?')
    await unfold(user, /^On hold/)
    expect([rowsIn('On hold'), rowsIn('In talk')]).toEqual([[QUESTION], [PROPOSAL]])
    await expectCount(1)
    expect(sent()).toEqual(['POST hold', 'POST envelopes'])
    await end('refused')
    expect([isWaiting(QUESTION), rowsIn('In talk')]).toEqual([true, [PROPOSAL]])
    await expectCount(2)
    await end('taken')
    expect([isWaiting(QUESTION), rowsIn('In talk')]).toEqual([true, [PROPOSAL]])
    await expectCount(2)
    expect(node.heldRequests()).toEqual({})
  })

  it('puts two off, the first of which the node takes while the second is under way', async () => {
    const { user, node, end } = start()
    await putOff(user, `Put off ${QUESTION}`)
    await putOff(user)
    await expectCount(1)
    await end('taken')
    await expectCount(1)
    await end('refused')
    await expectCount(2)
    expect(Object.keys(node.heldRequests())).toEqual([QUESTION_ID])
    expect(rowsIn('Inbox')).toContain(PROPOSAL)
    expect(rowsIn('Inbox')).not.toContain(QUESTION)
  })

  it('takes a comment as the last word on a request that is being taken back', async () => {
    const { user, sent, end } = start({ held: { [PROPOSAL_ID]: { at: AT } } })
    await user.click(await screen.findByRole('button', { name: 'Take it back now' }))
    await comment(user, 'Which date?')
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await end('taken')
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await end('taken')
    expect(sent()).toEqual(['DELETE hold', 'POST envelopes'])
    expect(rowsIn('In talk')).toEqual([PROPOSAL])
    await expectCount(2)
  })
})

it('moves a request also while the answer to another one stands there as not sent', async () => {
  const { user, end } = start()
  await user.click(await screen.findByRole('button', { name: 'Decide' }))
  await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await waitFor(() => expect(loadOutbox()).toHaveLength(1))
  await end('refused')
  await expectCount(3)
  await putOff(user, `Put off ${QUESTION}`)
  expect(rowsIn('Inbox')).toContain(PROPOSAL)
  expect(rowsIn('Inbox')).not.toContain(QUESTION)
  await expectCount(2)
})
