import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { currentQueryClient, renderApp } from '../test/render'
import { createTestNode, decideAsTestDevice } from '../test/testDevice'

const recent = async () => within(await screen.findByRole('region', { name: /Recent decisions/ }))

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
    // What the node refused has no button here: it is in the log, not kept by this browser.
    expect(within(refused as HTMLElement).queryByRole('button')).not.toBeInTheDocument()
  })

  it('adds a decision to the top as soon as it is sent, under the request’s own title, with no word of how far it has got', async () => {
    const user = userEvent.setup()
    renderApp({ earlierDecisions: false })
    await screen.findByRole('article')
    expect(screen.queryByRole('region', { name: /Recent decisions/ })).not.toBeInTheDocument()
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await waitFor(async () => expect((await recent()).getAllByRole('listitem')).toHaveLength(1))
    const [added] = (await recent()).getAllByRole('listitem')
    expect(added).toHaveTextContent('Add a second frontend agent')
    expect(added).toHaveTextContent('Chose “Approve”.')
    expect(added).not.toHaveTextContent(/Applied|Delivered|Sending|Saved/)
  })

  it('shows a decision the node queued as any other: nothing of the wait', async () => {
    const user = userEvent.setup()
    renderApp({ earlierDecisions: false, outcome: 'queued' })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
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
    expect(await screen.findByText('Recent decisions could not be loaded: The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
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
    expect(screen.queryByText(/Recent decisions could not be loaded/)).not.toBeInTheDocument()
  })
})
