import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { openComments, openDecide } from '@/test/inboxMenus'
import { holdFiles } from '@/test/partFiles'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, decideAsTestDevice } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { confirmSend, decideBox } from './decide/parts'
import { decidedDetail } from './request/documentParts'
import { commentDrawer } from './request/InboxItem'
import { openRequest } from './request/parts'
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
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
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
    const box = await openDecide()
    expect(box.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(box.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Fine.')
  })

  it('ends when its request leaves the list, and the keys move again', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    renderApp({ path: PROPOSAL_OPEN, node, enrolled: true, confirmBefore: true })
    await pressDecide(user)
    await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    // Decided from another device: the request is not there at the next read.
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: PROPOSAL_ID }, title: PROPOSAL, text: 'x' })
    await refreshQueries()
    // No other request opens in its place: it is said that this one is not there, and a key opens the first of the list.
    expect(await screen.findByText('This request is not in the inbox', { selector: '.framed-notice strong' })).toBeInTheDocument()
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
    const sheet = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    expect(sheet.querySelector('.confirm-note')).toHaveTextContent(/^Fine\.$/)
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

  it('are said in the menu to decide, where the key signs nothing, and the box comes with what was picked when asked again', async () => {
    const files = holdFiles(decideBox, 'refused')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await heading(PROPOSAL)
    // The number picks, and opens the menu.
    await user.keyboard('1')
    const menu = await screen.findByRole('dialog', { name: 'Decide' })
    expect(await within(menu).findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.decisions()).toHaveLength(0)
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    files.come()
    await user.click(within(menu).getByRole('button', { name: 'Load again' }))
    expect(await within(menu).findByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(node.decisions()).toHaveLength(0)
  })

  it('are said in the place of the comments, which can be closed, and what was written is there when they come', async () => {
    window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([[`acme:app:${PROPOSAL_ID}`, { text: 'A question.', choice: null }]]))
    const files = holdFiles(commentDrawer, 'refused')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click(await screen.findByRole('button', { name: /^Add a comment/ }))
    const comments = within(await screen.findByRole('complementary', { name: 'Comments' }))
    expect(await comments.findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    await user.click(comments.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /^Add a comment/ }))
    const again = await screen.findByRole('button', { name: 'Load again' })
    files.come()
    await user.click(again)
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('A question.')
    expect(node.envelopes()).toHaveLength(0)
  })

  it('leave the reason a device cannot sign in view, in the menu to decide', async () => {
    holdFiles(decideBox, 'refused')
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode(), enrolled: false })
    await waitFor(() => expect(document.querySelector('.request-mid .doc-cannot-sign')).not.toBeNull())
    await user.keyboard('1')
    const menu = await screen.findByRole('dialog', { name: 'Decide' })
    expect(await within(menu).findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(menu.querySelector('.doc-cannot-sign')).toHaveTextContent(/This device is not added in .+/)
    expect(document.querySelectorAll('.doc-cannot-sign')).toHaveLength(1)
  })

  it('leave the reason a device cannot sign in view, in the place of the comments', async () => {
    holdFiles(commentDrawer, 'refused')
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode(), enrolled: false })
    await waitFor(() => expect(document.querySelector('.request-mid .doc-cannot-sign')).not.toBeNull())
    await user.click(screen.getByRole('button', { name: /^Add a comment/ }))
    const comments = await screen.findByRole('complementary', { name: 'Comments' })
    expect(comments.querySelector('.doc-cannot-sign')).toHaveTextContent(/This device is not added in .+/)
    expect(document.querySelectorAll('.doc-cannot-sign')).toHaveLength(1)
  })

  it('leave that reason under the head alone, where the comments would not say it', async () => {
    holdFiles(commentDrawer, 'refused')
    const user = userEvent.setup()
    renderApp({ node: createTestNode(), enrolled: false })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await heading(QUESTION)
    await user.click(screen.getByRole('button', { name: /^Comments/ }))
    const comments = await screen.findByRole('complementary', { name: 'Comments' })
    expect(await within(comments).findByRole('alert')).toBeInTheDocument()
    await waitFor(() => expect(document.querySelectorAll('.doc-cannot-sign')).toHaveLength(1))
    expect(comments.querySelector('.doc-cannot-sign')).toBeNull()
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

describe('the files of the open request', () => {
  it('hold what is chosen and sent by the keys while they are on their way, and the request is drawn as it was when they come', async () => {
    const files = holdFiles(openRequest, 'late')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: PROPOSAL })).toBeNull()
    await user.keyboard('1')
    await user.keyboard('{Control>}{Enter}{/Control}')
    await act(async () => {
      files.come()
      await openRequest.load()
    })
    await heading(PROPOSAL)
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).not.toBeChecked()
    expect(node.decisions()).toHaveLength(0)
  })

  it('hold the key that sends with a decision kept from an earlier visit, which is signed only once the request is drawn and its menu is open', async () => {
    window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([[`acme:app:${PROPOSAL_ID}`, { text: 'Fine.', choice: 'approve' }]]))
    const files = holdFiles(openRequest, 'late')
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    await user.keyboard('{Control>}{Enter}{/Control}')
    await user.keyboard('{Control>}{Enter}{/Control}')
    // Time for a decision that should not be there to be signed and kept.
    await act(() => new Promise((resolve) => setTimeout(resolve, 150)))
    expect(node.envelopes()).toHaveLength(0)
    await act(async () => {
      files.come()
      await openRequest.load()
    })
    await heading(PROPOSAL)
    expect(node.envelopes()).toHaveLength(0)
    // The control: the same keys send what was kept, with the request in view.
    await user.keyboard('{Control>}{Enter}{/Control}')
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    await user.keyboard('{Control>}{Enter}{/Control}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })

  it('are said not to have come in the place of the request, with the list beside it, and it is drawn when asked again', async () => {
    const files = holdFiles(openRequest, 'refused')
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    expect(await screen.findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    files.come()
    await user.click(screen.getByRole('button', { name: 'Load again' }))
    expect(await heading(PROPOSAL)).toBeInTheDocument()
  })
})
