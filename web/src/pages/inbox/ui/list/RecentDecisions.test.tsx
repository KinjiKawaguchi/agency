import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { handled, openDecide } from '@/test/inboxMenus'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode, decideAsTestDevice } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const recent = async () => within(await handled())

describe('recently decided', () => {
  it('lists the earlier decisions under the pile, newest first, with a word only for the one the node refused', async () => {
    renderApp({ path: '/desk' })
    const list = await recent()
    const rows = list.getAllByRole('listitem')
    expect(rows).toHaveLength(4)
    expect(rows[0]).toHaveTextContent('Which hosting plan should the landing page use?')
    expect(rows[0]).toHaveTextContent('Chose “Free plan”.')
    // A decision logged without a label falls back to the option's key.
    expect(rows[2]).toHaveTextContent('Chose “approve”.')
    expect(list.getAllByText('Could not be sent')).toHaveLength(1)
    expect(rows[1]).toHaveTextContent('Could not be sent')
    for (const words of ['Applied', 'Delivered', 'Saved, not delivered', 'Not delivered yet', 'Tried ', 'Last error']) expect(list.queryByText(new RegExp(words))).not.toBeInTheDocument()
  })

  it('says nothing of a decision the node holds and has not delivered: no try, no wait, no error', async () => {
    renderApp()
    const [held] = (await recent()).getAllByRole('listitem')
    expect(held).toHaveTextContent('Which hosting plan should the landing page use?')
    expect(held).not.toHaveTextContent(/try|tried|error|delivered/i)
    // A decision the node holds says nothing of a refusal: it is on its way.
    expect(held).not.toHaveTextContent('did not accept')
    expect((held as HTMLElement).querySelector('.decided-detail')).toBeNull()
  })

  it('gives the reason a team’s node refused a decision', async () => {
    renderApp()
    const refused = (await recent()).getAllByRole('listitem')[1]
    expect(refused).toHaveTextContent('Could not be sent')
    expect(refused).toHaveTextContent('The node did not accept it: “That request was already decided.”')
    // What the node refused has no button to act on here: it is in the log, not kept by this browser. It only opens, to be read.
    expect(within(refused as HTMLElement).getAllByRole('button').map((button) => button.textContent)).toEqual(['Rename the export endpoint'])
  })

  it('adds a decision to the top as soon as it is sent, under the request’s own title, with no word of how far it has got', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, earlierDecisions: false })
    await screen.findByRole('article')
    expect(screen.queryByRole('region', { name: 'Handled' })).not.toBeInTheDocument()
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await waitFor(async () => expect((await recent()).getAllByRole('listitem')).toHaveLength(1))
    const [added] = (await recent()).getAllByRole('listitem')
    expect(added).toHaveTextContent('Add a second frontend agent')
    expect(added).toHaveTextContent('Chose “Approve”.')
    expect(added).not.toHaveTextContent(/Applied|Delivered|Sending|Saved/)
  })

  it('shows a decision the node queued as any other: nothing of the wait', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, earlierDecisions: false, outcome: 'queued' })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await waitFor(async () => expect((await recent()).getAllByRole('listitem')).toHaveLength(1))
    await new Promise((resolve) => setTimeout(resolve, 150))
    const [added] = (await recent()).getAllByRole('listitem')
    expect(added).toHaveTextContent('Chose “Approve”.')
    expect(added).not.toHaveTextContent(/delivered|Next try|Tried|Last error/i)
  })

  it('folds the older decisions behind a button', async () => {
    const node = createTestNode()
    const api = createApiClient((request) => node.handle(request))
    for (const target of ['r-20261124-110000-a1b2', 'r-20261124-113000-c3d4', 'app#14']) {
      await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: target.startsWith('app#') ? 'judge' : 'answer', target }, title: 'Earlier', text: 'Done.' })
    }
    const user = userEvent.setup()
    renderApp({ node, enrolled: true })
    const list = await recent()
    expect(await list.findAllByRole('listitem')).toHaveLength(6)
    await user.click(list.getByRole('button', { name: 'Show 1 more' }))
    expect(list.getAllByRole('listitem')).toHaveLength(7)
  })

  it('does not stop the desk when the log cannot be read, and says so', async () => {
    renderApp({ decisionLogFailsWith: 500 })
    expect(await screen.findByRole('option', { name: /Add a second frontend agent/ })).toBeInTheDocument()
    expect(await screen.findByText('What was handled could not be loaded: The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
    expect(screen.queryByText(/The decision log could not be read/)).toBeNull()
  })

  it('keeps the decisions it has when a later read of the log fails: it says it could not load only a log it never had', async () => {
    const node = createTestNode({})
    let isFailing = false
    const client = createApiClient(async (request) => {
      if (isFailing && new URL(request.url, 'http://mock.local').pathname === '/api/decisions') return new Response(JSON.stringify({ error: 'The node is down.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      return node.handle(request)
    })
    renderApp({ node, client })
    expect((await recent()).getAllByRole('listitem')).toHaveLength(4)
    isFailing = true
    await currentQueryClient().refetchQueries({ queryKey: ['decisions'] })
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    expect((await recent()).getAllByRole('listitem')).toHaveLength(4)
    expect(screen.queryByText(/What was handled could not be loaded/)).not.toBeInTheDocument()
  })

  it('opens a decision to read the request it answered, as it was, with the option chosen marked and the note sent with it', async () => {
    const user = userEvent.setup()
    const { history } = renderApp()
    await user.click((await recent()).getByRole('button', { name: 'Which hosting plan should the landing page use?' }))
    const opened = await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    expect(history.location.search).toContain('decided%3Ae-20261125-0910-0001')
    const options = within(opened).getByRole('list', { name: 'Options' })
    const chosen = within(options).getAllByRole('listitem').filter((option) => option.getAttribute('aria-current') === 'true')
    expect(chosen).toHaveLength(1)
    expect(chosen[0]).toHaveTextContent('Free plan')
    expect(chosen[0]).toHaveTextContent('Your choice')
    expect(within(options).getAllByRole('listitem')[1]).toHaveTextContent('Paid plan')
    expect(within(options).getAllByRole('listitem')[1]).not.toHaveTextContent('Your choice')
    expect(opened).toHaveTextContent('Your note')
    expect(opened).toHaveTextContent('The free plan is enough until launch.')
    // The request's explanation and its thread, as the open request showed them; nothing to decide with.
    expect(opened).toHaveTextContent('The landing page goes live next week.')
    expect(opened).toHaveTextContent('Traffic so far fits the free plan.')
    expect(within(opened).queryByRole('textbox')).not.toBeInTheDocument()
    expect(within(opened).queryByRole('checkbox')).not.toBeInTheDocument()
    expect(within(opened).queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
  })

  it('opens a decision the node kept no request for with what was decided, and says why the rest is not there', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click((await recent()).getByRole('button', { name: 'Adopt the new lint rules' }))
    const opened = await screen.findByRole('article', { name: 'Adopt the new lint rules' })
    expect(opened).toHaveTextContent('Chose “approve”.')
    expect(opened).toHaveTextContent('Approved.')
    expect(opened).toHaveTextContent('The node did not keep this request, so only what you decided is shown.')
  })

  it('opens a decision made here with the request it answered and the option chosen', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, earlierDecisions: false })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    const open = await waitFor(async () => (await recent()).getByRole('button', { name: /^Add a second frontend agent/ }))
    await user.click(open)
    const opened = await screen.findByRole('article', { name: /Add a second frontend agent/ })
    const chosen = within(within(opened).getByRole('list', { name: 'Options' })).getAllByRole('listitem').filter((option) => option.getAttribute('aria-current') === 'true')
    expect(chosen.map((option) => option.textContent)).toEqual([expect.stringContaining('Approve')])
  })

  it('marks the open decision, and only it, as open, and a refused one as failed', async () => {
    const user = userEvent.setup()
    renderApp()
    const list = await recent()
    await user.click(list.getByRole('button', { name: 'Which hosting plan should the landing page use?' }))
    await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    const open = list.getByRole('button', { name: 'Which hosting plan should the landing page use?' })
    expect(open).toHaveAttribute('aria-current', 'true')
    expect(open.closest('li')?.className).toBe('decided is-open')
    const others = list.getAllByRole('listitem').filter((row) => !row.contains(open))
    expect(others.map((row) => row.className)).toEqual(['decided is-failed', 'decided', 'decided'])
    for (const row of others) expect(within(row).queryByRole('button', { current: true })).not.toBeInTheDocument()
  })

  it('opens each decision with its own request, one after the other, and never shows the one before it while the next is read', async () => {
    const node = createTestNode()
    let release = () => {}
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname.endsWith('/decisions/e-20261125-0910-0001')) await gate
      return node.handle(request)
    })
    const user = userEvent.setup()
    renderApp({ node, client, enrolled: true })
    await user.click((await recent()).getByRole('button', { name: 'Adopt the new lint rules' }))
    expect(await screen.findByRole('article', { name: 'Adopt the new lint rules' })).toHaveTextContent('The node did not keep this request')
    await user.click((await recent()).getByRole('button', { name: 'Which hosting plan should the landing page use?' }))
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.queryByText(/The node did not keep this request/)).not.toBeInTheDocument()
    release()
    const opened = await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    expect(await within(opened).findByText(/The landing page goes live next week\./)).toBeInTheDocument()
  })

  it('lists a priority set as a line that opens nothing: it answered no request', async () => {
    const node = createTestNode({ prioritize: true })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'prioritize', target: 'app#14' }, title: 'Fix the flaky export', text: '', choice: 'high' })
    renderApp({ node, enrolled: true, earlierDecisions: false })
    const list = await recent()
    const row = await list.findByText('Fix the flaky export')
    expect(row.tagName).toBe('SPAN')
    expect(list.queryByRole('button', { name: 'Fix the flaky export' })).not.toBeInTheDocument()
  })

  it('says a decision that left the log is not there', async () => {
    renderApp({ path: '/desk?item=decided%3Ae-gone' })
    expect(await screen.findByText('This decision is not in the log any more: the node keeps the last 500.')).toBeInTheDocument()
  })
})
