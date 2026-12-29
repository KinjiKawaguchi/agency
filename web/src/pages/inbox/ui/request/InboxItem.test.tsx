import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type ThreadMessage } from '@/api/teamview'
import { openComments, openDecide, openMenu, showOthers } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { withRequestFor, PROPOSAL_OPEN } from '@/test/views'
import { EMPTY_DRAFT } from '@/entities/draft'
import { openItems } from '@/entities/request'
import { teamOf } from '@/test/views'
import { actionsOf } from '../decide/actions'
import { warmInbox } from '@/test/warmPages'
import { filterTree } from '../list/narrow/menus'

beforeAll(() => Promise.all([warmInbox(), filterTree.load()]))

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const messages = (count: number): ThreadMessage[] => Array.from({ length: count }, (_, index) => ({ from: 'lead', text: `Post ${index + 1}`, at: `2026-11-24T12:${String(index).padStart(2, '0')}:00Z` }))
const withThread = (title: string, thread: ThreadMessage[]) => ({ ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === title ? { ...request, thread } : request)) })
const itemsOf = () => openItems([teamOf(sampleTeamView)])
const itemFor = (title: string) => itemsOf().find((item) => item.request.title === title) as ReturnType<typeof itemsOf>[number]
const postsOf = () => within(screen.getByRole('list', { name: 'Comments, oldest first' })).getAllByRole('listitem')

describe('what the buttons of the box offer', () => {
  it('has a decision need an option, and a comment need words, on a request that asks for a decision', () => {
    const item = itemFor(PROPOSAL)
    expect(actionsOf(item, EMPTY_DRAFT)).toEqual({ primary: 'decide', isPrimaryReady: false, hasComment: true, isCommentReady: false, keySends: 'comment' })
    expect(actionsOf(item, { text: '', choice: 'approve' })).toMatchObject({ isPrimaryReady: true, isCommentReady: false, keySends: 'primary' })
    expect(actionsOf(item, { text: ' words ', choice: null })).toMatchObject({ isPrimaryReady: false, isCommentReady: true, keySends: 'comment' })
    // Words with an option picked: the key decides, as the main button does, with the words as a note.
    expect(actionsOf(item, { text: 'words', choice: 'approve' })).toMatchObject({ keySends: 'primary' })
  })

  it('has a question replied to with an option or with words, and no button for a comment', () => {
    const item = itemFor(QUESTION)
    expect(actionsOf(item, EMPTY_DRAFT)).toEqual({ primary: 'reply', isPrimaryReady: false, hasComment: false, isCommentReady: false, keySends: 'primary' })
    expect(actionsOf(item, { text: 'words', choice: null })).toMatchObject({ isPrimaryReady: true, keySends: 'primary' })
    expect(actionsOf(item, { text: '', choice: sampleTeamView.requests.find((request) => request.title === QUESTION)?.options[0]?.key ?? null }).isPrimaryReady).toBe(true)
  })

  it('has a request with no options answered with words, and no button for a comment', () => {
    const item = itemFor(PENDING)
    expect(actionsOf(item, EMPTY_DRAFT)).toMatchObject({ primary: 'decide', isPrimaryReady: false, hasComment: false })
    expect(actionsOf(item, { text: 'Drop it.', choice: null })).toMatchObject({ isPrimaryReady: true, keySends: 'primary' })
  })
})

describe('a comment over the node’s limit', () => {
  const LIMIT = 4000
  const sendable = (text: string, choice: string | null) => {
    const actions = actionsOf(itemFor(PROPOSAL), { text, choice })
    return [actions.isPrimaryReady, actions.isCommentReady]
  }

  it('is sent at the limit and at its trimmed length, and held one over, with a decision or alone', () => {
    expect(sendable('a'.repeat(LIMIT), 'approve')).toEqual([true, true])
    expect(sendable(`  ${'a'.repeat(LIMIT)}\n`, 'approve')).toEqual([true, true])
    expect(sendable('a'.repeat(LIMIT + 1), 'approve')).toEqual([false, false])
    expect(sendable('a'.repeat(LIMIT + 1), null)).toEqual([false, false])
  })

  it('counts a character the way the node does, by Unicode scalar value: an emoji is one, so one more makes it over by one', () => {
    expect(sendable('a'.repeat(LIMIT - 1) + '\u{1F44D}', 'approve')).toEqual([true, true])
    expect(sendable('a'.repeat(LIMIT - 1) + '\u{1F44D}\u{1F44D}', 'approve')).toEqual([false, false])
  })

  it('says the limit and by how much only once the text is over, next to the box', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    const note = (await openComments()).getByRole('textbox', { name: 'Comment' })
    await user.click(note)
    await user.paste('a'.repeat(LIMIT))
    expect(screen.queryByText(/is over by/)).toBeNull()
    expect(note).not.toHaveAttribute('aria-invalid', 'true')
    await user.paste('\u{1F44D}')
    const line = screen.getByText('A comment is at most 4,000 characters. It is over by 1.')
    expect(line).toHaveAttribute('role', 'status')
    expect(note.getAttribute('aria-describedby')?.split(' ')).toContain(line.id)
    expect(note).toHaveAttribute('aria-invalid', 'true')
    expect(screen.getByRole('button', { name: 'Send a comment' })).toBeDisabled()
    await user.paste('a'.repeat(1203))
    expect(screen.getByText('A comment is at most 4,000 characters. It is over by 1,204.')).toBeInTheDocument()
  })
})

describe('the open request', () => {
  it('is its title with who asks and when, what can be done, and what the author wrote; the box and the comments are closed until they are asked for', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    const title = await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect([...(title.nextElementSibling as HTMLElement).querySelectorAll('.request-from, .request-team, .request-when')].map((part) => part.textContent)).toEqual(['Lead', 'App', expect.stringMatching(/ago$|^Just now$|\d/)])
    const tools = within(screen.getByRole('group', { name: 'Comment and decide' }))
    expect(tools.getAllByRole('button').map((button) => button.getAttribute('aria-label'))).toEqual(['Show this request in full screen', 'Add a comment', 'Decide'])
    expect(await screen.findByText(/The web client epic is behind its forecast by four days\./)).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
  })

  it('opens the comments from its head, says there are none yet, and closes them by their button', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await openComments()
    const drawer = screen.getByRole('complementary', { name: 'Comments' })
    expect(within(drawer).getByRole('heading', { name: 'Comments' })).toBeInTheDocument()
    expect(within(drawer).getByText('No comments yet')).toBeInTheDocument()
    await user.click(within(drawer).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
  })

  it('has the comments of a question only to read: its words are the reply, in the menu', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const drawer = await openComments(QUESTION)
    expect(drawer.queryByRole('textbox')).toBeNull()
    expect(screen.getByRole('button', { name: /^Comments \(\d+\)$/ })).toHaveAttribute('aria-pressed', 'true')
  })

  it('lists the comments oldest first, without the explanation, which is read beside them, and names a decision and the viewer’s own post', async () => {
    const view = withThread(PROPOSAL, [
      { from: 'lead', text: 'Older', at: '2026-11-24T12:00:00Z' },
      { from: 'owner', by: 'alice', text: 'Mine', at: '2026-11-24T12:10:00Z' },
      { from: 'owner', by: 'alice', text: '', choice: 'approve', at: '2026-11-24T12:20:00Z' },
    ])
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view }) })
    await openComments(PROPOSAL)
    const posts = postsOf()
    expect(posts).toHaveLength(3)
    expect(posts[0]).toHaveTextContent(/^Lead.*Older$/)
    expect(posts[1]).toHaveTextContent(/^You.*Mine$/)
    expect(posts[2]).toHaveTextContent(/^You\s*chose “Approve”/)
    // The viewer's own stand apart from the others'.
    expect(posts.map((post) => post.classList.contains('is-mine'))).toEqual([false, true, true])
  })

  it('says "You" of a post whose `by` is the viewer’s account id, and of no other member’s, even one the runtime names the same', async () => {
    // A post's `by` is an org member id; `from` is the runtime's name, which two members can share (a decider the team's people does not list is written as `owner`).
    const view = withThread(PROPOSAL, [
      { from: 'lead', text: 'The author', at: '2026-11-24T12:00:00Z' },
      { from: 'owner', by: 'alice', text: 'By the account', at: '2026-11-24T12:10:00Z' },
      { from: 'owner', by: 'bob', text: 'By another member under the same name', at: '2026-11-24T12:20:00Z' },
      { from: 'lead', by: 'alice', text: 'By the account under another name', at: '2026-11-24T12:30:00Z' },
    ])
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view }) })
    await openComments(PROPOSAL)
    const posts = postsOf()
    expect(posts[0]).toHaveTextContent(/^Lead.*The author$/)
    expect(posts[1]).toHaveTextContent(/^You.*By the account$/)
    expect(posts[2]).toHaveTextContent(/^Alice.*By another member under the same name$/)
    expect(posts[3]).toHaveTextContent(/^You.*By the account under another name$/)
  })

  it('names a post with no `by` by its author, even when the runtime’s name for it is the viewer’s own', async () => {
    // The sample node names its viewer `owner`; a post the team runtime wrote under that name carries no member id.
    const view = withThread(PROPOSAL, [
      { from: 'owner', text: 'Written by the team runtime', at: '2026-11-24T12:10:00Z' },
      { from: 'seat', by: 'alice', text: 'Answered for a seat', at: '2026-11-24T12:20:00Z' },
    ])
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view }) })
    await openComments(PROPOSAL)
    const posts = postsOf()
    expect(posts[0]).toHaveTextContent(/^Alice.*Written by the team runtime$/)
    expect(posts[1]).toHaveTextContent(/^You.*Answered for a seat$/)
  })

  it('shows the six newest posts, and folds the older ones behind a button', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view: withThread(PROPOSAL, messages(9)) }) })
    await openComments(PROPOSAL)
    const texts = () => postsOf().filter((post) => post.querySelector('.inbox-post-text') !== null && !post.classList.contains('is-first')).map((post) => post.querySelector('.inbox-post-text')?.textContent)
    expect(texts()).toEqual(['Post 4', 'Post 5', 'Post 6', 'Post 7', 'Post 8', 'Post 9'])
    await user.click(screen.getByRole('button', { name: 'Show 3 older' }))
    expect(texts()).toHaveLength(9)
    await user.click(screen.getByRole('button', { name: 'Fold the older posts' }))
    expect(texts()).toHaveLength(6)
  })

  it('has no fold for a short thread', async () => {
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view: withThread(PROPOSAL, messages(6)) }) })
    await openComments(PROPOSAL)
    expect(screen.queryByRole('button', { name: /older/ })).not.toBeInTheDocument()
  })

  it('sends only a comment from the button for it, with what was picked left out, and keeps the pick', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Not before December.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'Not before December.' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })

  it('sends words alone from the keyboard as the button that names the key does: a comment, never a decision', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'Words only.')
    expect(screen.getByRole('button', { name: 'Send a comment' })).toHaveAttribute('title', expect.stringMatching(/^Send a comment \((⌘|Ctrl) Enter\)$/))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'Words only.' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })

  it('decides from the keyboard once an option is picked, as the button that then names the key does', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'With a note.')
    expect(screen.getByRole('button', { name: /^Decide with/ })).toHaveAttribute('title', expect.stringMatching(/^Decide with .* \((⌘|Ctrl) Enter\)$/))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'With a note.' })
  })

  it('sends nothing from the keyboard while the words have a problem, or while an IME composition is open', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    const field = (await openComments()).getByRole('textbox', { name: 'Comment' })
    await user.click(field)
    await user.paste('x'.repeat(4001))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await user.clear(field)
    await user.type(field, 'かんじ')
    // An Enter that confirms a conversion, with Cmd held: the browser marks it as part of the composition.
    fireEvent.keyDown(field, { key: 'Enter', metaKey: true, isComposing: true })
    fireEvent.keyDown(field, { key: 'Enter', metaKey: true, keyCode: 229 })
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(node.decisions()).toEqual([])
  })

  it('has the team’s tag narrow the inbox to the team, and take it off again', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    const tag = await screen.findByRole('button', { name: /Acme \/ App/ })
    expect(tag).toHaveAttribute('aria-pressed', 'false')
    await user.click(tag)
    expect(tag).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByRole('button', { name: 'Remove Acme / App' })).toBeInTheDocument()
    await user.click(tag)
    expect(screen.queryByRole('button', { name: 'Remove Acme / App' })).not.toBeInTheDocument()
  })

  it('takes the org off a condition and puts the team in its place, so that the team’s tag narrows to the team', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    await waitFor(() => expect(screen.queryAllByRole('option').length).toBeGreaterThan(1))
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Acme' }))
    expect(screen.getByRole('button', { name: 'Remove Acme' })).toBeInTheDocument()
    await user.click(screen.getByTitle('Show only this team’s requests'))
    expect(screen.queryByRole('button', { name: 'Remove Acme' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove Acme / App' })).toBeInTheDocument()
  })

  it('gives each post a key of its own when one person posts twice in the same second', async () => {
    const errors: string[] = []
    const spy = vi.spyOn(console, 'error').mockImplementation((...args: unknown[]) => void errors.push(String(args[0])))
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view: withThread(PROPOSAL, [{ from: 'lead', text: 'One', at: '2026-11-24T12:00:00Z' }, { from: 'lead', text: 'Two', at: '2026-11-24T12:00:00Z' }]) }) })
    await openComments(PROPOSAL)
    expect(screen.getByText('One')).toBeInTheDocument()
    expect(screen.getByText('Two')).toBeInTheDocument()
    expect(errors.filter((message) => message.includes('same key'))).toEqual([])
    spy.mockRestore()
  })

  it('says it waits for another member, with no box to decide, when it is not the viewer’s', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', view: withRequestFor('frontend') })
    await showOthers()
    await user.click(await screen.findByRole('option', { name: /nightly export include archived projects/ }))
    expect(screen.getByRole('article')).toHaveTextContent('Waiting for Frontend’s reply')
    expect(within(screen.getByRole('article')).queryByRole('textbox')).not.toBeInTheDocument()
    expect(within(screen.getByRole('article')).queryByRole('button', { name: /^(Decide|Reply)/ })).not.toBeInTheDocument()
    // The comments can still be read, and none can be written.
    expect((await openComments()).queryByRole('textbox')).toBeNull()
  })
})

describe('a change that waits for the root key’s signature, opened', () => {
  it('shows the command that signs it, which can be copied', async () => {
    const user = userEvent.setup()
    const written: string[] = []
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (text: string) => void written.push(text) }, configurable: true })
    renderApp({ path: '/desk', node: createTestNode({ rootChanges: [{ id: 'c1', org: 'acme', kind: 'addMember', member: 'carol', label: 'Carol', what: 'add member carol (Carol)', receivedAt: '2026-11-24T10:00:00Z' }] }) })
    await user.click(await screen.findByRole('option', { name: /Add Carol to/ }))
    const detail = screen.getByRole('article')
    expect(within(detail).getByRole('heading', { level: 2 })).toHaveTextContent('Add Carol to the organization')
    // Whom it is about stands on its card, by name and id, over the org they join: nothing says who asked for it, which the node does not give.
    expect(detail).toHaveTextContent('Add member Carol (carol)')
    const card = detail.querySelector('.change-card') as HTMLElement
    expect(card.querySelector('.change-who')).toHaveTextContent('Carol')
    expect(card.querySelector('.change-who small')).toHaveTextContent('carol')
    expect(within(card).getByText('Added to').nextElementSibling).toHaveTextContent('Acme')
    expect(detail).toHaveTextContent('To sign them together, run this on the root key’s node:')
    await user.click(within(detail).getByRole('button', { name: 'Copy' }))
    expect(written).toEqual(['agency root-sign'])
    expect(await within(detail).findByText('Copied.')).toBeInTheDocument()
    Reflect.deleteProperty(navigator, 'clipboard')
  })
})
