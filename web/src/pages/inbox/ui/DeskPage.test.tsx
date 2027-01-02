import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { handled, openComments, openDecide, openFailedAnswer, openMenu, showOthers } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { draftOf, keptDrafts } from '@/entities/draft'
import { createTestNode, decideAsTestDevice } from '@/test/testDevice'
import { pile } from '@/test/pile'
import { withRequestFor, PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'
import { filterTree } from './list/narrow/menus'

beforeAll(() => Promise.all([warmInbox(), filterTree.load()]))

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const inbox = async () => within(await screen.findByRole('region', { name: 'Inbox' }))

describe('decision desk filtered to an org', () => {
  afterEach(() => window.localStorage.clear())

  it('keeps the org chosen for the next time the desk opens, and goes back to every org with one step', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Lab' }))
    expect(await (await inbox()).findByRole('option', { name: /Publish the notebook under the lab’s name\?/ })).toBeInTheDocument()
    expect((await inbox()).queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    cleanup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await screen.findByRole('button', { name: 'Filter (1)' })).toHaveClass('is-on')
    expect(await (await inbox()).findByRole('option', { name: /Publish the notebook under the lab’s name\?/ })).toBeInTheDocument()
    expect((await inbox()).queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Lab' }))
    expect(await (await inbox()).findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen'))).toEqual([])
  })

  it('keeps its choice for the inbox alone: an org chosen on another screen does not narrow it', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Lab' }))
    expect(await screen.findByRole('button', { name: 'Filter (1)' })).toBeInTheDocument()
    const kept = Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen.'))
    expect(kept.map((key) => key.split('.').at(-1))).toEqual(['inbox'])
    cleanup()

    const [inboxKey] = kept
    for (const other of ['talk', 'history', 'members']) window.localStorage.setItem(inboxKey!.replace(/inbox$/, other), '["lab"]')
    window.localStorage.removeItem(inboxKey!)
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await (await inbox()).findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
  })
})

describe('a link to a request that is not on the desk', () => {
  const GONE = '/desk?item=acme%3Aapp%3Ar-gone'

  it('says it is not there, once every team was read, and opens no other request in its place', async () => {
    renderApp({ path: GONE })
    expect(await screen.findByText('This request is not in the inbox', { selector: '.framed-notice strong' })).toBeInTheDocument()
    const pane = screen.getByRole('article')
    expect(within(pane).queryByRole('heading')).toBeNull()
    expect(within(pane).getByText('It may have been decided elsewhere, withdrawn, or no longer be waiting for you.')).toBeVisible()
    expect(within(pane).getAllByRole('button')).toEqual([
      within(pane).getByRole('button', { name: 'Back to the Inbox' }),
    ])
    expect(within(pane).queryByRole('textbox')).toBeNull()
    const list = await screen.findByRole('region', { name: 'Inbox' })
    expect(within(list).getAllByRole('option').length).toBeGreaterThan(1)
    expect(within(list).queryByRole('option', { selected: true })).toBeNull()
  })

  it('sends nothing with the keys while no request is open in its place', async () => {
    const user = userEvent.setup()
    const errors: unknown[] = []
    const onError = (event: ErrorEvent) => errors.push(event.error)
    window.addEventListener('error', onError)
    try {
      const { node } = renderApp({ path: GONE })
      await screen.findByText('This request is not in the inbox')
      await user.keyboard('{Meta>}{Enter}{/Meta}')
      await new Promise((resolve) => setTimeout(resolve, 100))
      expect(errors).toEqual([])
      expect(node.decisions()).toEqual([])
    } finally {
      window.removeEventListener('error', onError)
    }
  })

  it('says the request may be there when its team could not be read', async () => {
    const node = createTestNode({})
    const client = createApiClient((request) => new URL(request.url).pathname.endsWith('/teams/app/view')
      ? Promise.resolve(Response.json({ error: 'The team cannot be read.' }, { status: 403 }))
      : node.handle(request))
    renderApp({ path: GONE, node, client })
    expect(await screen.findByText('This request was not found. It may be in a team that could not be read.')).toBeInTheDocument()
    expect(screen.queryByText('This request is not in the inbox')).toBeNull()
  })

  it('waits while a team is still being read, and opens no other request meanwhile', async () => {
    let release = () => {}
    const gate = new Promise<void>((resolve) => { release = resolve })
    const node = createTestNode({})
    let isAsked = false
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname.includes('/teams/')) { isAsked = true; await gate }
      return node.handle(request)
    })
    renderApp({ path: GONE, node, client })
    await waitFor(() => expect(isAsked).toBe(true))
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
    expect(screen.queryByRole('heading', { level: 2, name: PROPOSAL })).toBeNull()
    release()
    expect(await screen.findByText('This request is not in the inbox')).toBeInTheDocument()
  })

  it('keeps waiting for the team a request may be in while others are read, and then opens it', async () => {
    let release = () => {}
    const gate = new Promise<void>((resolve) => { release = resolve })
    const node = createTestNode({ moreOrgs: true })
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname.includes('/orgs/lab/teams/notebook')) await gate
      return node.handle(request)
    })
    renderApp({ path: '/desk?item=lab%3Anotebook%3Ar-20261123-100000-a7b8', moreOrgs: true, node, client })
    expect((await screen.findAllByText(PROPOSAL)).length).toBeGreaterThan(0)
    expect(screen.queryByText(/is not in the inbox|was not found/)).toBeNull()
    expect(screen.queryByRole('heading', { level: 2, name: PROPOSAL })).toBeNull()
    release()
    expect(await screen.findByRole('heading', { level: 2, name: 'Publish the notebook under the lab’s name?' })).toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    renderApp({ path: GONE, locale: 'ja' })
    expect(await screen.findByText('このリクエストはありません')).toBeInTheDocument()
  })

  it('opens the first request when the link names none, as before, and a request that is there when it names one', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
  })
})

describe('decision desk', () => {
  it('names the list, says no sentence of the totals, and opens the newest decision first', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    // The list settles when every team has loaded: the three requests for the viewer are in it, and no sentence says the totals again.
    const list = await screen.findByRole('region', { name: 'Inbox' })
    await waitFor(() => expect(within(within(list).getByRole('listbox', { name: 'Inbox' })).getAllByRole('option')).toHaveLength(3))
    expect(screen.getByRole('heading', { level: 1, name: 'Inbox' })).toBeInTheDocument()
    expect(screen.queryByText(/^Requests for you/)).not.toBeInTheDocument()
    expect(screen.queryByText(/waiting for a reply: \d/)).not.toBeInTheDocument()
    const paper = screen.getByRole('article')
    expect(within(paper).getByRole('heading', { level: 2 })).toHaveTextContent(PROPOSAL)
    expect(paper.querySelector('.request-meta')).toHaveTextContent(/Lead.*App/)
    expect(within(paper.querySelector('.request-meta') as HTMLElement).getByRole('button', { name: 'Lead' })).toBeInTheDocument()
  })

  it('marks a recent decision that is open as the open one in the list', async () => {
    const user = userEvent.setup()
    renderApp()
    const recent = within(await handled())
    await user.click(recent.getByRole('button', { name: 'Which hosting plan should the landing page use?' }))
    await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    expect(recent.getByRole('button', { name: 'Which hosting plan should the landing page use?' })).toHaveAttribute('aria-current', 'true')
  })

  it('groups the pile, and lists a request for someone else apart once the filter says so', async () => {
    renderApp({ view: withRequestFor('frontend') })
    const list = await inbox()
    const headings = () => list.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)
    const waiting = () => within(list.getByRole('listbox', { name: 'Inbox' })).getAllByRole('option')
    // The log of what was handled is a read of its own, which can answer after the list is there.
    await waitFor(() => expect(headings()).toEqual(['Handled4Could not be sent']))
    expect(waiting()).toHaveLength(3)
    await showOthers()
    expect(headings()).toEqual(['Waiting for another member’s reply1', 'Handled4Could not be sent'])
    expect(waiting()).toHaveLength(3)
  })

  it('keeps the answer and note on the proposal until the reader chooses the next request', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))

    const receipt = await screen.findByText('Decided on “Approve”')
    const paper = within(screen.getByRole('article', { name: PROPOSAL }))
    expect(paper.getByText('Start next week.')).toBeInTheDocument()
    expect(receipt).toBeVisible()
    const handled = await screen.findByRole('region', { name: 'Handled' })
    await waitFor(() => expect(within(handled).getByRole('button', { name: PROPOSAL })).toHaveAttribute('aria-current', 'true'))
    expect(paper.queryByRole('button', { name: 'Decide' })).toBeNull()
    await user.keyboard('{Control>}{Enter}{/Control}')
    await user.click(paper.getByRole('button', { name: 'Next request' }))
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()).toEqual([
      { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, choice: 'approve', choiceLabel: 'Approve', text: 'Start next week.' },
    ])
  })

  it('sends text with no option picked as a comment, which decides nothing', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    // The decision needs an option; the words alone go as a comment, from the comments.
    expect((await openDecide()).getByRole('button', { name: 'Decide' })).toBeDisabled()
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Can we start in December instead?')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))

    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()).toEqual([
      { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, text: 'Can we start in December instead?' },
    ])
    expect(node.decisions()[0]).not.toHaveProperty('choice')
    expect(node.decisions()[0]).not.toHaveProperty('choiceLabel')
  })

  it('has the words of a comment go with a decision once an option is picked: they are one draft', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Soon.')
    expect(screen.getByRole('button', { name: 'Send a comment' })).toBeEnabled()
    const box = await openDecide()
    await user.click(box.getByRole('checkbox', { name: /Approve/ }))
    expect(box.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Soon.')
    expect(screen.getByRole('button', { name: 'Decide with “Approve”' })).toBeInTheDocument()
  })

  it('calls text on a question with options a comment too, and a question without options answers with it', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const question = await openDecide(QUESTION)
    expect(question.getByRole('button', { name: 'Reply' })).toBeDisabled()
    await user.type(question.getByRole('textbox', { name: /^Reply \(/ }), 'Depends on the budget.')
    // A question is replied to with words or with an option: there is no second button for a comment.
    expect(question.getByRole('button', { name: 'Reply' })).toBeEnabled()
    expect(screen.queryByRole('button', { name: 'Send a comment' })).not.toBeInTheDocument()
    await user.click(screen.getByRole('option', { name: new RegExp(PENDING) }))
    // This one has no options, so there is nothing to pick: what is written is the answer.
    const pending = await openDecide(PENDING)
    await user.type(pending.getByRole('textbox', { name: 'Your answer' }), 'Later.')
    expect(pending.getByRole('button', { name: 'Decide' })).toBeEnabled()
  })

  it('names the box of a comment apart from what the empty box says, and tells whom it reaches', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    const box = (await openComments()).getByRole('textbox', { name: 'Comment' })
    expect(box).toHaveAttribute('placeholder', 'Comment to Lead')
    expect(box).toHaveAccessibleDescription('Sent without a decision, it reaches Lead and waits for a reply.')
  })

  it('answers a pending decision as a judgement on its work item', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(PENDING) }))
    const box = await openDecide(PENDING)
    await user.type(box.getByRole('textbox', { name: 'Your answer' }), 'Drop it in the next release.')
    await user.click(box.getByRole('button', { name: 'Decide' }))
    await waitFor(() =>
      expect(node.decisions()).toEqual([{ org: 'acme', team: 'app', answerWith: { kind: 'judge', target: 'app#14' }, title: PENDING, text: 'Drop it in the next release.' }]),
    )
  })

  it('replies to a question, listed with the decisions, with the question’s own answer target', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const box = await openDecide(QUESTION)
    await user.type(box.getByRole('textbox', { name: /^Reply \(/ }), 'Depends on the budget.')
    await user.click(box.getByRole('button', { name: 'Reply' }))
    await waitFor(() =>
      expect(node.decisions()).toEqual([
        { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-110000-a1b2' }, title: QUESTION, text: 'Depends on the budget.' },
      ]),
    )
  })

  it('takes the answered document off the pile at once, and keeps it off once the node has it', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The request leaves the pile after signing. Its answer stays in the open document.
    await waitFor(() => expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument())
    expect(await screen.findByText('Decided on “Reject”')).toBeVisible()
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Sending decisions' })).not.toBeInTheDocument())
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
    expect(screen.getByRole('article')).toHaveTextContent(PROPOSAL)
    expect(screen.getByRole('article')).toHaveTextContent('Decided on “Reject”')
  })

  it('picks options with number keys and sends with Cmd+Enter', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await user.keyboard('2')
    // The menu to decide opens on what the key picked.
    expect(await screen.findByRole('checkbox', { name: /Reject/ })).toBeChecked()
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ answerWith: { target: 'r-20261124-113000-c3d4' }, choice: 'reject' })
  })

  it('moves through the pile with j and k', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await user.keyboard('j')
    expect(screen.getByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    await user.keyboard('k')
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
  })

  it('does not treat keys typed into the note as shortcuts', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'j2k')
    expect(screen.getByRole('textbox', { name: 'Comment' })).toHaveValue('j2k')
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect((await openDecide()).getByRole('checkbox', { name: /Reject/ })).not.toBeChecked()
  })

  it('refuses to send an empty answer', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    // Nothing is picked or written: the button that decides cannot be pressed.
    const box = await openDecide()
    expect(box.getByRole('button', { name: 'Decide' })).toBeDisabled()
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.decisions()).toEqual([])
  })

  it('shows a request for someone else as read-only', async () => {
    const user = userEvent.setup()
    // A draft is kept for it (as a reload brings back), so that only the rule that it is not the viewer's to decide stops it from being sent.
    window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([['acme:app:r-20261124-120000-e5f6', { text: 'Include them.', choice: 'yes' }]]))
    const { node } = renderApp({ view: withRequestFor('frontend') })
    await showOthers()
    await user.click(await screen.findByRole('option', { name: /nightly export include archived projects/ }))
    // Once short on its row of the list, and once in full on the open request.
    expect(screen.getAllByText(/^Waiting for Frontend/)).toHaveLength(2)
    expect(screen.queryByRole('button', { name: 'Reply' })).not.toBeInTheDocument()
    await user.keyboard('1')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 200))
    expect(node.decisions()).toEqual([])
    expect(screen.queryByText(/Sent\./)).not.toBeInTheDocument()
  })

  it('does not ask to confirm a request for someone else when the keys send', async () => {
    const user = userEvent.setup()
    // A draft is kept for it, and the confirmation is on: only the rule that it is not the viewer's to decide keeps the confirmation from opening.
    window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([['acme:app:r-20261124-120000-e5f6', { text: 'Include them.', choice: 'yes' }]]))
    renderApp({ view: withRequestFor('frontend'), confirmBefore: true })
    await showOthers()
    await user.click(await screen.findByRole('option', { name: /nightly export include archived projects/ }))
    await screen.findAllByText(/Waiting for Frontend’s reply/)
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('keeps a refused answer in a disclosure after a refreshed read no longer shows the request', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const other = createApiClient((request) => node.handle(request))
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && request.url.endsWith('/envelopes')) {
        await decideAsTestDevice(other, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, text: 'x' })
      }
      return node.handle(request)
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await screen.findByRole('button', { name: 'Decide again' })
    await refreshQueries()
    const failed = await openFailedAnswer(PROPOSAL)
    expect(within(failed).getByText('It is no longer there. Open the page again to check.')).toBeInTheDocument()
    expect(failed).not.toHaveTextContent('That request is not open.')
    expect(failed).toHaveTextContent('Could not be sent')
    await user.click(within(failed).getByRole('button', { name: `Discard: ${PROPOSAL}` }))
    expect(pile.queryByText(PROPOSAL)).toBeNull()
    await waitFor(() => expect(draftOf(keptDrafts('alice').drafts, 'acme:app:r-20261124-113000-c3d4').choice).toBe('reject'))
  })

  it('warns when a team’s data is a copy that could not be refreshed', async () => {
    renderApp({ siteError: 'connection refused' })
    expect(await screen.findByText(/^The requests of .+ could not be read$/)).toBeInTheDocument()
    expect(screen.getByText('Its node could not be reached: connection refused')).toBeInTheDocument()
  })

  it('says a copy that could not be refreshed in the web’s words when the node gave a code, and not the node’s', async () => {
    renderApp({ siteError: 'connection refused', siteErrorCode: 'refused' })
    expect(await screen.findByText('The team’s node answered with an error.')).toBeInTheDocument()
    expect(screen.queryByText(/connection refused/)).not.toBeInTheDocument()
  })

  it('offers nothing to answer from a team whose node no longer serves it, and says so, as the node lists none of its requests as the viewer’s', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => {
      const response = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/orgs/acme/teams/app/view') return response
      const snapshot = (await response.json()) as Record<string, unknown>
      const notServed = { ...snapshot, mine: [], waitingOnViewer: [], source: { kind: 'replica', fetchedAt: '2026-11-24T10:00:00Z', triedAt: '2026-11-24T12:00:00Z', errorCode: 'notServed' } }
      return new Response(JSON.stringify(notServed), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ node, client })
    expect(await screen.findByText('The team’s node does not offer what was asked.')).toBeInTheDocument()
    await inbox()
    expect(screen.queryByRole('checkbox', { name: /Approve/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
    expect((await inbox()).queryByRole('listbox')).not.toBeInTheDocument()
  })

  it('says nothing about a copy that was refreshed fine', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument()
  })

  it('takes a queued decision as the node having it', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, outcome: 'queued' })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The node took it (queued): nothing of that is said, and the request stays off the pile while the node's log says it is queued.
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(await within(await handled()).findByText(PROPOSAL)).toBeInTheDocument()
    expect(screen.queryByText('Saved, not delivered')).not.toBeInTheDocument()
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
  })

  it('shows the node’s refusal when the waiting row opens and gives back the draft when discarded', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, refuseDecisionsWith: 'The decision has expired.' })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    const failed = await screen.findByRole('option', { name: /Add a second frontend agent.*Could not be sent/ })
    await user.click(failed)
    expect(within(screen.getByRole('article', { name: PROPOSAL })).getByText(/The decision has expired\./)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Decide again' }))
    expect((await openDecide()).getByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('shows earlier messages on a request', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await openComments(QUESTION)
    expect(screen.getByText('What does the load test cover?')).toBeInTheDocument()
    expect(screen.getByText('Ten times the current peak traffic for one hour.')).toBeInTheDocument()
  })

  it('says the node could not answer when it returns a server failure', async () => {
    renderApp({ failWith: 503 })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  })

  it('shows the proposal body as formatted text, with its headings below the title (', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click(await screen.findByText(/Read the document/))
    expect(await screen.findByRole('heading', { level: 4, name: 'Proposal' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 4, name: 'Cost' })).toBeInTheDocument()
  })

  it('shows the board as the drafter of a pending decision', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(PENDING) }))
    expect(screen.getByRole('article').querySelector('.request-from')).toHaveTextContent(/^board$/)
  })
})
