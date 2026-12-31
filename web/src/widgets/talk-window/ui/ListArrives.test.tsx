import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { OnDemand } from '@/shared/lib/loading'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { FIRST, serializeState, type WindowState } from '../model/windowState'

// The files of the choice of a conversation come, or do not, when the test says so.
const held = vi.hoisted(() => ({ source: undefined as unknown, loads: [] as Array<{ arrive: () => void; fail: () => void }> }))
vi.mock('./parts', async (original) => {
  const source = () => held.source as OnDemand<unknown>
  return { ...await original<typeof import('./parts')>(), agentList: { now: () => source().now(), load: () => source().load() } }
})
// How often files are asked for again by themselves is a test of its own (askAgain.test.ts): here each load is one try.
vi.mock('@/shared/lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('same') }))

let list: unknown
beforeAll(async () => {
  list = (await import('@/features/conversation-list')).AgentList
  await Promise.all([warmInbox(), import('./TalkWindow')])
})
beforeEach(async () => {
  const { onDemand } = await import('@/shared/lib/loading')
  held.loads = []
  held.source = onDemand(() => new Promise((resolve, reject) => held.loads.push({ arrive: () => resolve(list), fail: () => reject(new TypeError('not loaded')) })))
})

const FAILED = 'This part could not be loaded.'
const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const last = () => held.loads.at(-1) as (typeof held.loads)[number]

/** The window as it was left on this device. */
async function open(state: WindowState) {
  window.localStorage.setItem('agency.talk.window.alice', serializeState(state))
  renderApp({ path: '/desk', node: createTestNode({ conversations: true }), enrolled: true })
  const talk = await screen.findByRole('complementary', { name: 'Talk' })
  return { talk, inWindow: within(talk), user: userEvent.setup() }
}

describe('the choice of a conversation whose files are late', () => {
  it('is asked for once the window stands on a conversation, and nothing is said where that fails', async () => {
    const { inWindow } = await open({ ...FIRST, presence: 'open', place: LEAD })
    expect(await inWindow.findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
    await waitFor(() => expect(held.loads).toHaveLength(1))
    await act(async () => last().fail())
    expect(inWindow.queryByText(FAILED)).not.toBeInTheDocument()
    expect(inWindow.getByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('has its shape from the press on, under the way back, and says that it did not come and is asked for again', async () => {
    const { talk, inWindow, user } = await open({ ...FIRST, presence: 'open', place: LEAD })
    await waitFor(() => expect(held.loads).toHaveLength(1))
    await user.click(await inWindow.findByRole('button', { name: 'Lead Team App' }))
    expect(inWindow.getByRole('heading', { name: 'Choose a conversation' })).toBeInTheDocument()
    expect(inWindow.getByRole('button', { name: 'Back to the conversation' })).toBeInTheDocument()
    expect(talk.querySelector('[aria-busy="true"] .tw-list-shape')).not.toBeNull()

    await act(async () => last().fail())
    expect(await inWindow.findByRole('alert')).toHaveTextContent(FAILED)
    expect(inWindow.getByRole('button', { name: 'Back to the conversation' })).toBeInTheDocument()
    await user.click(inWindow.getByRole('button', { name: 'Load again' }))
    await waitFor(() => expect(held.loads).toHaveLength(2))
    await act(async () => last().arrive())
    expect(await inWindow.findByRole('button', { name: 'Open the conversation with Lead' })).toBeInTheDocument()
    expect(inWindow.queryByText(FAILED)).not.toBeInTheDocument()
    expect(talk.querySelector('.tw-list-shape')).toBeNull()
  })

  it('is asked for with the window where it opens on the choice, once', async () => {
    const { talk, inWindow } = await open({ ...FIRST, presence: 'open' })
    await waitFor(() => expect(talk.querySelector('.tw-list-shape')).not.toBeNull())
    expect(held.loads).toHaveLength(1)
    await act(async () => last().arrive())
    expect(await inWindow.findByRole('button', { name: 'Open the conversation with Lead' })).toBeInTheDocument()
    expect(held.loads).toHaveLength(1)
  })
})
