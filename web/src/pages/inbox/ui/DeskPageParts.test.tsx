import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { holdFiles } from '@/test/partFiles'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, decideAsTestDevice } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { confirmSend } from './decide/parts'
import { decidedDetail } from './request/parts'
import { PROPOSAL_OPEN } from '@/test/views'

vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('same') }))

beforeAll(() => warmInbox())
afterEach(() => vi.restoreAllMocks())

// The parts of the inbox that come on demand: what a request keeps while their files are on their way or do not come, and that the confirmation is never about another request than the open one.

const PROPOSAL = 'Add a second frontend agent'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const QUESTION = 'Which database should the app use in production?'

const place = () => screen.findByRole('dialog', { name: 'Confirm sending' })
const heading = (name: string) => screen.findByRole('heading', { level: 2, name })

/** Picks Approve, writes a note and presses Decide. */
async function pressDecide(user: ReturnType<typeof userEvent.setup>): Promise<void> {
  await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Fine.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
}

describe('the confirmation and the open request', () => {
  it('ends when another request is opened while its files are on their way: it does not come later, nor when the first is opened again', async () => {
    const files = holdFiles(confirmSend, 'late')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await pressDecide(user)
    expect(within(await place()).getByRole('status')).toHaveTextContent('Loading…')
    await user.click(screen.getByRole('option', { name: new RegExp(QUESTION) }))
    await heading(QUESTION)
    expect(screen.queryByRole('dialog', { name: 'Confirm sending' })).toBeNull()
    await act(async () => {
      files.come()
      await confirmSend.load()
    })
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await user.click(screen.getByRole('option', { name: new RegExp(PROPOSAL) }))
    await heading(PROPOSAL)
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(node.decisions()).toHaveLength(0)
  })

  it('is cancelled by Escape while its files are on their way: it does not come later, and what was picked and written stays', async () => {
    const files = holdFiles(confirmSend, 'late')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await pressDecide(user)
    await place()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog', { name: 'Confirm sending' })).toBeNull()
    await act(async () => {
      files.come()
      await confirmSend.load()
    })
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(node.decisions()).toHaveLength(0)
    expect(screen.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Fine.')
  })

  it('ends when its request leaves the list, and the keys move again', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    renderApp({ path: PROPOSAL_OPEN, node, enrolled: true, confirmBefore: true })
    await pressDecide(user)
    await screen.findByRole('alertdialog', { name: 'Send this?' })
    // Decided from another device: the request is not there at the next read.
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: PROPOSAL_ID }, title: PROPOSAL, text: 'x' })
    await refreshQueries()
    // No other request opens in its place: it is said that this one is not there, and a key opens the first of the list.
    expect(await screen.findByText(/This request is not in the inbox/)).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
    await user.keyboard('j')
    await heading(QUESTION)
    expect(node.decisions()).toHaveLength(1)
  })
})

describe('files that do not come', () => {
  it('are said in the place of the confirmation, which signs nothing, keeps what was picked and written, and comes when asked again', async () => {
    const files = holdFiles(confirmSend, 'refused')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await pressDecide(user)
    expect(await within(await place()).findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
    files.come()
    await user.click(within(await place()).getByRole('button', { name: 'Load again' }))
    const sheet = await screen.findByRole('alertdialog', { name: 'Send this?' })
    expect(sheet).toHaveTextContent('You chose “Approve”.')
    expect(sheet).toHaveTextContent('Note: Fine.')
    expect(node.decisions()).toHaveLength(0)
  })

  it('leave a way to cancel the confirmation, after which the keys move again', async () => {
    holdFiles(confirmSend, 'refused')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await pressDecide(user)
    await user.click(within(await place()).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog', { name: 'Confirm sending' })).toBeNull()
    await user.keyboard('j')
    await heading(QUESTION)
    expect(node.decisions()).toHaveLength(0)
  })

  it('are said in the place of a recent decision, with the list beside it, and it is drawn when asked again', async () => {
    const files = holdFiles(decidedDetail, 'refused')
    const user = userEvent.setup()
    renderApp({ path: '/desk?item=decided%3Ae-20261125-0910-0001' })
    expect(await screen.findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    files.come()
    await user.click(screen.getByRole('button', { name: 'Load again' }))
    expect(await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })).toBeInTheDocument()
  })
})
