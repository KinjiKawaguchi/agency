import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode, decideAsTestDevice } from '../test/testDevice'
import { pile } from '../test/pile'
import { withRequestFor } from '../test/views'

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const inbox = async () => within(await screen.findByRole('region', { name: 'Inbox' }))

describe('decision desk filtered to an org', () => {
  afterEach(() => window.localStorage.clear())

  it('keeps the org chosen for the next time the desk opens, and goes back to every org with one step', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
await user.click(screen.getByRole('button', { name: 'Search and narrow' }))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(await screen.findByRole('button', { name: 'Lab (all)' }))
    expect(await (await inbox()).findByRole('option', { name: /Publish the notebook under the lab’s name\?/ })).toBeInTheDocument()
    expect((await inbox()).queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    cleanup()
    renderApp({ path: '/desk', moreOrgs: true })
    expect(await screen.findByRole('button', { name: 'Search and narrow (1)' })).toHaveClass('is-on')
    expect(await (await inbox()).findByRole('option', { name: /Publish the notebook under the lab’s name\?/ })).toBeInTheDocument()
    expect((await inbox()).queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove Lab' }))
    expect(await (await inbox()).findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen'))).toEqual([])
  })

  it('keeps its choice for the inbox alone: an org chosen on another screen does not narrow it', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
await user.click(screen.getByRole('button', { name: 'Search and narrow' }))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(await screen.findByRole('button', { name: 'Lab (all)' }))
    expect(await screen.findByRole('button', { name: 'Filter (1)' })).toBeInTheDocument()
    const kept = Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen.'))
    expect(kept.map((key) => key.split('.').at(-1))).toEqual(['inbox'])
    cleanup()

    const [inboxKey] = kept
    for (const other of ['talk', 'history', 'members']) window.localStorage.setItem(inboxKey!.replace(/inbox$/, other), '["lab"]')
    window.localStorage.removeItem(inboxKey!)
    renderApp({ path: '/desk', moreOrgs: true })
    expect(await (await inbox()).findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Search and narrow' })).not.toHaveClass('is-on')
  })
})

describe('decision desk filtered to a team', () => {
  it('shows only that team’s requests, and says so as a chip of the filter band that takes the team away', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/desk?team=lab%2Fnotebook', moreOrgs: true })
    const chip = await screen.findByRole('button', { name: 'Remove Notebook' })
    expect(within(screen.getByRole('group', { name: 'Conditions applied' })).getByRole('button', { name: 'Remove Notebook' })).toBe(chip)
    expect(screen.getByRole('button', { name: 'Search and narrow (1)' })).toHaveClass('is-on')
    expect(await screen.findByRole('heading', { level: 2, name: 'Publish the notebook under the lab’s name?' })).toBeInTheDocument()
    expect(screen.queryByText(PROPOSAL)).not.toBeInTheDocument()
    expect(screen.queryByText(/Showing only/)).not.toBeInTheDocument()
    await user.click(chip)
    await waitFor(() => expect(history.location.pathname + history.location.search).toBe('/desk'))
    expect(screen.queryByRole('button', { name: 'Remove Notebook' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Search and narrow' })).not.toHaveClass('is-on')
    expect((await screen.findAllByText(PROPOSAL)).length).toBeGreaterThan(0)
  })

  it('takes the team away with the other conditions when they are all taken off', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/desk?team=lab%2Fnotebook', moreOrgs: true })
    await screen.findByRole('button', { name: 'Remove Notebook' })
    await user.click(screen.getByRole('button', { name: 'Search and narrow (1)' }))
    await user.click(screen.getByRole('button', { name: 'Filter (1)' }))
    await user.selectOptions(screen.getByRole('combobox', { name: 'Order' }), 'Most participants waiting first')
    await user.click(screen.getByRole('button', { name: 'Remove all' }))
    await waitFor(() => expect(history.location.search).toBe(''))
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
  })

  it('says the team asked for is not one of the viewer’s, shows every team’s requests, and has a way to clear it', async () => {
    renderApp({ path: '/desk?team=nowhere%2Fnone' })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    const note = screen.getByText(/You do not have the team/).closest('p') as HTMLElement
    expect(note).toHaveTextContent('You do not have the team “nowhere/none”. Every team is shown.')
    expect(within(note).getByRole('link', { name: 'Show all teams' })).toHaveAttribute('href', '/desk')
    expect(screen.queryByText(/Showing only/)).not.toBeInTheDocument()
  })

  it('says nothing of it for a team the viewer has, or when no team is asked for', async () => {
    renderApp({ path: '/desk?team=lab%2Fnotebook', moreOrgs: true })
    await screen.findByRole('button', { name: 'Remove Notebook' })
    expect(screen.queryByText(/You do not have the team/)).not.toBeInTheDocument()
    cleanup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(screen.queryByText(/You do not have the team/)).not.toBeInTheDocument()
  })

  it('says it in Japanese, and names what was asked for as the node would print it', async () => {
    renderApp({ path: '/desk?team=no%E2%80%AEwhere%2Fnone', locale: 'ja' })
    expect(await screen.findByText(/はありません。すべてのチームを表示しています。/)).toHaveTextContent('チーム「no?where/none」はありません。すべてのチームを表示しています。')
  })
})

describe('a link to a request that is not on the desk', () => {
  const GONE = '/desk?item=acme%3Aapp%3Ar-gone'

  it('says it is not there, once every team was read, and opens no other request in its place', async () => {
    renderApp({ path: GONE })
    expect(await screen.findByText('This request is not in the inbox. It was decided, or it no longer waits for your answer.')).toBeInTheDocument()
    const pane = screen.getByRole('article')
    expect(within(pane).queryByRole('heading')).toBeNull()
    expect(within(pane).queryByRole('button')).toBeNull()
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
      await screen.findByText('This request is not in the inbox. It was decided, or it no longer waits for your answer.')
      await user.keyboard('{Meta>}{Enter}{/Meta}')
      await new Promise((resolve) => setTimeout(resolve, 100))
      expect(errors).toEqual([])
      expect(node.decisions()).toEqual([])
    } finally {
      window.removeEventListener('error', onError)
    }
  })

  it('says it may be in a team that could not be read, when one could not', async () => {
    renderApp({ path: GONE, moreOrgs: true })
    expect(await screen.findByText('This request was not found. It may be in a team that could not be read.')).toBeInTheDocument()
    expect(screen.queryByText('This request is not in the inbox. It was decided, or it no longer waits for your answer.')).toBeNull()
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
    expect(await screen.findByText('This request is not in the inbox. It was decided, or it no longer waits for your answer.')).toBeInTheDocument()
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
    expect(await screen.findByText('このリクエストは、インボックスにありません。決定されたか、あなたの返事を待たなくなりました。')).toBeInTheDocument()
  })

  it('opens the first request when the link names none, as before, and a request that is there when it names one', async () => {
    renderApp({ path: '/desk' })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
  })
})

describe('decision desk', () => {
  it('names the list, counts each group in its heading with no sentence of the totals, and opens the newest decision first', async () => {
    renderApp()
    // The groups' counts settle when every team has loaded: the three requests for the viewer are in them, and no sentence says the totals again.
    const list = await screen.findByRole('region', { name: 'Inbox' })
    await waitFor(() => expect(Array.from(list.querySelectorAll('.inbox-group-head')).filter((head) => /^(Needs a reply|Needs a signature)/.test(head.textContent?.replace(/^\W+/, '') ?? '')).reduce((sum, head) => sum + Number(head.querySelector('.count')?.textContent), 0)).toBe(3))
    expect(screen.getByRole('heading', { level: 1, name: 'Inbox' })).toBeInTheDocument()
    expect(screen.queryByText(/^Requests for you/)).not.toBeInTheDocument()
    expect(screen.queryByText(/waiting for a reply: \d/)).not.toBeInTheDocument()
    const paper = screen.getByRole('article')
    expect(within(paper).getByRole('heading', { level: 2 })).toHaveTextContent(PROPOSAL)
    expect(within(paper).getByText(/^From Lead/)).toBeInTheDocument()
  })

  it('marks a recent decision that is open as the open one in the list', async () => {
    const user = userEvent.setup()
    renderApp()
    const recent = within(await screen.findByRole('region', { name: /Recent decisions/ }))
    await user.click(recent.getByRole('button', { name: 'Which hosting plan should the landing page use?' }))
    await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    expect(recent.getByRole('button', { name: 'Which hosting plan should the landing page use?' })).toHaveAttribute('aria-current', 'true')
  })

  it('groups the pile and lists a request for someone else apart', async () => {
    renderApp({ view: withRequestFor('frontend') })
    const headings = (await inbox()).getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent?.replace('▾', ''))
    expect(headings).toEqual(['Needs a reply3', 'Recent decisions4', 'Waiting for another member’s reply1'])
  })

  it('sends the chosen option and the note with the request’s own answer target, and opens the next document at once', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))

    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()).toEqual([
      { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, choice: 'approve', choiceLabel: 'Approve', text: 'Start next week.' },
    ])
  })

  it('sends text with no option picked as a comment, which decides nothing', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.type(await screen.findByLabelText(/^Comment/), 'Can we start in December instead?')
    // The decision needs an option; the words alone go as a comment, which is the other button.
    expect(screen.getByRole('button', { name: 'Decide' })).toBeDisabled()
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))

    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()).toEqual([
      { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, text: 'Can we start in December instead?' },
    ])
    expect(node.decisions()[0]).not.toHaveProperty('choice')
    expect(node.decisions()[0]).not.toHaveProperty('choiceLabel')
  })

  it('reads as a decision again once an option is picked, and as the plain verb while nothing is written', async () => {
    const user = userEvent.setup()
    renderApp()
    expect(await screen.findByRole('button', { name: 'Decide' })).toBeInTheDocument()
    await user.type(screen.getByLabelText(/^Comment/), 'Soon.')
    expect(screen.getByRole('button', { name: 'Send a comment' })).toBeInTheDocument()
    await user.click(screen.getByRole('checkbox', { name: /Approve/ }))
    expect(screen.getByRole('button', { name: 'Decide with “Approve”' })).toBeInTheDocument()
  })

  it('calls text on a question with options a comment too, and a question without options answers with it', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    expect(screen.getByRole('button', { name: 'Reply' })).toBeDisabled()
    await user.type(screen.getByLabelText(/^Reply \(/), 'Depends on the budget.')
    // A question is replied to with words or with an option: there is no second button for a comment.
    expect(screen.getByRole('button', { name: 'Reply' })).toBeEnabled()
    expect(screen.queryByRole('button', { name: 'Send a comment' })).not.toBeInTheDocument()
    await user.click(screen.getByRole('option', { name: new RegExp(PENDING) }))
    // This one has no options, so there is nothing to pick: what is written is the answer.
    await user.type(screen.getByLabelText('Your answer'), 'Later.')
    expect(screen.getByRole('button', { name: 'Decide' })).toBeEnabled()
  })

  it('names the box above it, not only inside it', async () => {
    renderApp()
    const box = await screen.findByRole('textbox', { name: /^Comment/ })
    const label = document.querySelector(`label[for="${box.id}"]`)
    expect(label).toHaveTextContent('Comment (optional). A question goes here too. Sent without a decision, it reaches Lead and waits for a reply. Written with a decision, it is a note.')
  })

  it('answers a pending decision as a judgement on its work item', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(PENDING) }))
    await user.type(screen.getByRole('textbox', { name: 'Your answer' }), 'Drop it in the next release.')
    await user.click(screen.getByRole('button', { name: 'Decide' }))
    await waitFor(() =>
      expect(node.decisions()).toEqual([{ org: 'acme', team: 'app', answerWith: { kind: 'judge', target: 'app#14' }, title: PENDING, text: 'Drop it in the next release.' }]),
    )
  })

  it('replies to a question, listed with the decisions, with the question’s own answer target', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.type(screen.getByLabelText(/^Reply \(/), 'Depends on the budget.')
    await user.click(screen.getByRole('button', { name: 'Reply' }))
    await waitFor(() =>
      expect(node.decisions()).toEqual([
        { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-110000-a1b2' }, title: QUESTION, text: 'Depends on the budget.' },
      ]),
    )
  })

  it('takes the answered document off the pile at once, and keeps it off once the node has it', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The answer is signed before the page lets go of the document, so it is waited for: a check right after the click raced
    // the signing on a busy machine.
    await waitFor(() => expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument())
    expect(screen.getByRole('article')).toHaveTextContent(PENDING)
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Sending decisions' })).not.toBeInTheDocument())
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
  })

  it('picks options with number keys and sends with Cmd+Enter', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    await screen.findByRole('article')
    await user.keyboard('2')
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ answerWith: { target: 'r-20261124-113000-c3d4' }, choice: 'reject' })
  })

  it('moves through the pile with j and k', async () => {
    const user = userEvent.setup()
    renderApp()
    await screen.findByRole('article')
    await user.keyboard('j')
    expect(screen.getByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    await user.keyboard('k')
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
  })

  it('does not treat keys typed into the note as shortcuts', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.type(await screen.findByRole('textbox', { name: /^Comment/ }), 'j2k')
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('j2k')
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect(screen.getByRole('checkbox', { name: /Reject/ })).not.toBeChecked()
  })

  it('refuses to send an empty answer', async () => {
    const user = userEvent.setup()
    const { node } = renderApp()
    // Nothing is picked or written: the button to decide is off, and says what is needed.
    const decide = await screen.findByRole('button', { name: 'Decide' })
    expect(decide).toBeDisabled()
    expect(screen.getByText('To decide, choose an option.')).toBeInTheDocument()
    await user.click(decide)
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.decisions()).toEqual([])
  })

  it('shows a request for someone else as read-only', async () => {
    const user = userEvent.setup()
    // A draft is kept for it (as a reload brings back), so that only the rule that it is not the viewer's to decide stops it from being sent.
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([['acme:app:r-20261124-120000-e5f6', { text: 'Include them.', choice: 'yes' }]]))
    const { node } = renderApp({ view: withRequestFor('frontend') })
    await user.click(await screen.findByRole('option', { name: /nightly export include archived projects/ }))
    expect(screen.getAllByText(/Waiting for Frontend’s reply/)).toHaveLength(2)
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
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([['acme:app:r-20261124-120000-e5f6', { text: 'Include them.', choice: 'yes' }]]))
    renderApp({ view: withRequestFor('frontend'), confirmBefore: true })
    await user.click(await screen.findByRole('option', { name: /nightly export include archived projects/ }))
    await screen.findAllByText(/Waiting for Frontend’s reply/)
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('keeps a decision the node refused among the recent decisions, and discarding it gives back the request and what was chosen', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    renderApp({ node, enrolled: true })
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    // Answer the request behind the viewer's back, so the node no longer has it.
    await decideAsTestDevice(createApiClient((request) => node.handle(request)), { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: 'r-20261124-113000-c3d4' }, title: PROPOSAL, text: 'x' })
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The request is off the pile and the failure is a row of the recent decisions, told in our words for a 404 and not in the node's; discarding gives it back with what was chosen.
    const recent = await screen.findByRole('region', { name: 'Recent decisions' })
    expect(await within(recent).findByText('It is no longer there. Open the page again to check.')).toBeInTheDocument()
    expect(recent).not.toHaveTextContent('That request is not open.')
    expect(recent.querySelector('.is-kept.is-failed')).toHaveTextContent('Could not be sent')
    await user.click(within(recent).getByRole('button', { name: `Discard: ${PROPOSAL}` }))
    await user.click(await pile.findByText(PROPOSAL))
    expect(await screen.findByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('warns when a team’s data is a copy that could not be refreshed', async () => {
    renderApp({ siteError: 'connection refused' })
    expect(await screen.findByText(/Showing a copy of this team from .*Its node could not be reached: connection refused/)).toBeInTheDocument()
  })

  it('says a copy that could not be refreshed in the web’s words when the node gave a code, and not the node’s', async () => {
    renderApp({ siteError: 'connection refused', siteErrorCode: 'refused' })
    expect(await screen.findByText(/Showing a copy of this team from .*The team’s node answered with an error\.$/)).toBeInTheDocument()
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
    expect(await screen.findByText(/Showing a copy of this team from .*The team’s node does not offer what was asked\.$/)).toBeInTheDocument()
    await inbox()
    expect(screen.queryByRole('checkbox', { name: /Approve/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Decide/ })).not.toBeInTheDocument()
    expect((await inbox()).queryByRole('heading', { level: 2, name: /^(Needs a reply)/ })).not.toBeInTheDocument()
  })

  it('says nothing about a copy that was refreshed fine', async () => {
    renderApp()
    await screen.findByRole('article')
    expect(screen.queryByText(/Showing a copy/)).not.toBeInTheDocument()
  })

  it('takes a queued decision as the node having it', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ outcome: 'queued' })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    // The node took it (queued): nothing of that is said, and the request stays off the pile while the node's log says it is queued.
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(await within(await screen.findByRole('region', { name: 'Recent decisions' })).findByText(PROPOSAL)).toBeInTheDocument()
    expect(screen.queryByText('Saved, not delivered')).not.toBeInTheDocument()
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
  })

  it('keeps a refused decision among the recent decisions with the node’s words, and gives the draft back when it is discarded', async () => {
    const user = userEvent.setup()
    renderApp({ refuseDecisionsWith: 'The decision has expired.' })
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    const recent = await screen.findByRole('region', { name: 'Recent decisions' })
    expect(await within(recent).findByText(/The decision has expired\./)).toBeInTheDocument()
    await user.click(within(recent).getByRole('button', { name: `Discard: ${PROPOSAL}` }))
    await user.click(await pile.findByText(PROPOSAL))
    expect(await screen.findByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('shows earlier messages on a request', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    expect(screen.getByText('What does the load test cover?')).toBeInTheDocument()
    expect(screen.getByText('Ten times the current peak traffic for one hour.')).toBeInTheDocument()
  })

  it('says the node could not answer when it returns a server failure', async () => {
    renderApp({ failWith: 503 })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  })

  it('shows the proposal body as formatted text, with its headings below the title (', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByText(/Read the document/))
    expect(await screen.findByRole('heading', { level: 4, name: 'Proposal' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 4, name: 'Cost' })).toBeInTheDocument()
  })

  it('shows the board as the drafter of a pending decision', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(PENDING) }))
    expect(screen.getByRole('article')).toHaveTextContent('From board')
  })
})
