/** What is put off while going through the requests one after another goes on at the press, with a node that answers late, refuses, or is not reached. */
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { heldWrites, REFUSED_WITH } from '@/test/heldWrites'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { runScreen } from './parts'

beforeAll(async () => {
  await warmInbox()
  await runScreen.load()
})
beforeEach(() => playPopovers())

const PENDING = 'Drop support for the old export format?'

const run = () => screen.findByRole('dialog', { name: 'One by one' })
const isOpen = async (title: string) => within(await run()).findByRole('heading', { level: 2, name: title })
const queryOpen = () => within(screen.getByRole('dialog', { name: 'One by one' })).queryByRole('heading', { level: 2, name: PENDING })
const titleOf = async () => (await within(await run()).findByRole('heading', { level: 2 })).textContent
const option = async (name: RegExp) => within(await run()).findByRole('button', { name })

/** Leaves the open one for last, and waits for the next to be drawn, until the pending decision is open or each had its turn. */
async function skipToPending(user: ReturnType<typeof userEvent.setup>): Promise<void> {
  for (let turn = 0; turn < 3 && queryOpen() === null; turn += 1) {
    const before = await titleOf()
    await user.click(await option(/^Skip/))
    await waitFor(async () => expect(await titleOf()).not.toBe(before))
  }
  await isOpen(PENDING)
}

/** Starts the screen on a node whose writes wait for the test, and puts the open request off with no time. */
async function startAndPutOff() {
  const node = createTestNode({ requestHolds: true })
  const line = heldWrites(node)
  const user = userEvent.setup()
  renderApp({ path: '/desk', node, client: line.client, keyStore: testKeyStore() })
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  await run()
  await skipToPending(user)
  expect(within(await run()).getByText('3 left')).toBeInTheDocument()
  const later = await option(/^Put off$/)
  await user.click(later)
  act(() => document.getElementById(later.getAttribute('popovertarget') ?? '')?.showPopover())
  await user.click(await screen.findByRole('button', { name: 'No time' }))
  return { ...line, node, user }
}

describe('putting a request off in the run', () => {
  it('goes on to the next and says so before the node has answered', async () => {
    const { node, end } = await startAndPutOff()
    expect(queryOpen()).toBeNull()
    expect(document.querySelector('.run-last')).toHaveTextContent(/^On hold/)
    expect(within(await run()).getByText('2 left')).toBeInTheDocument()
    expect(node.heldRequests()).toEqual({})
    await end('taken')
    expect(within(await run()).getByText('2 left')).toBeInTheDocument()
    expect(Object.keys(node.heldRequests())).toHaveLength(1)
  })

  it.each(['refused', 'unreached'] as const)('has it wait in the run again, says why, and says no more that it is put off, where the write is %s', async (how) => {
    const { user, end } = await startAndPutOff()
    await end(how)
    expect(await screen.findByText(how === 'refused' ? new RegExp(REFUSED_WITH.replace('.', '\\.')) : /^The request was not put off\./)).toBeInTheDocument()
    expect(document.querySelector('.run-last')).toBeNull()
    expect(within(await run()).getByText('3 left')).toBeInTheDocument()
    await skipToPending(user)
  })

  it('opens it again at Undo before the node has answered, and then takes it back at the node', async () => {
    const { user, node, sent, end } = await startAndPutOff()
    await user.click(await option(/^Undo/))
    expect(await isOpen(PENDING)).toBeInTheDocument()
    expect(within(await run()).getByText('3 left')).toBeInTheDocument()
    await end('taken')
    expect(queryOpen()).toBeInTheDocument()
    expect(sent()).toEqual(['POST hold', 'DELETE hold'])
    await end('taken')
    await waitFor(() => expect(node.heldRequests()).toEqual({}))
    expect(queryOpen()).toBeInTheDocument()
  })
})
