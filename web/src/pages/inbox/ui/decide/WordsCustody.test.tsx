import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { CONVERSATIONS_KEY } from '@/api/queries'
import { openComments, openDecide } from '@/test/inboxMenus'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const QUESTION = 'Which database should the app use in production?'
const WORDS = 'Words reach the team’s agents, so the team takes them only from a browser or app it lets write to its agents. A choice alone is taken from any of yours.'

describe('the answer box says who takes an answer in words', () => {
  it('says nothing while only an option is chosen, and says it once words are written', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const box = await openDecide()
    await user.click(box.getByRole('checkbox', { name: /Approve/ }))
    expect(box.queryByText(WORDS)).not.toBeInTheDocument()

    const field = box.getByRole('textbox')
    await user.type(field, 'Ship it on Friday')
    expect(box.getByText(WORDS).closest('[data-slot="info-content"]')).toBeNull()

    await user.clear(field)
    expect(box.queryByText(WORDS)).not.toBeInTheDocument()
  })
})

describe('the comments say who takes a comment', () => {
  const ABOUT = 'Which devices can send comments'
  /** The words where they are in sight: under the box, and not behind the mark. */
  const inSight = (comments: Awaited<ReturnType<typeof openComments>>) => comments.queryAllByText(WORDS).filter((one) => one.closest('[data-slot="info-content"]') === null)
  /** A node whose agent of the team takes words only from these places of a key; the key of the test's browser is in a file. */
  const nodeTaking = (takesCustody: readonly string[]) =>
    createTestNode({ conversations: true, conversationAnswers: { list: { agents: [{ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', isAwaitingReply: false, takesCustody }], unavailable: [] } } })

  it('says it behind a mark beside the heading, also while the box is empty, and has no line under the box', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const comments = await openComments()
    const mark = comments.getByRole('button', { name: ABOUT })
    expect(mark.previousElementSibling).toBe(comments.getByRole('heading', { name: 'Comments' }))
    const said = () => comments.getByText(WORDS)
    expect(said()).toHaveAttribute('data-slot', 'info-content')
    expect(said()).toHaveAttribute('id', mark.getAttribute('aria-controls'))

    await user.type(comments.getByRole('textbox'), 'Ship it on Friday')
    expect(inSight(comments)).toEqual([])
    expect(said()).toHaveAttribute('data-slot', 'info-content')
  })

  it('says it in Japanese', async () => {
    renderApp({ path: PROPOSAL_OPEN, locale: 'ja' })
    const comments = await openComments()
    expect(comments.getByRole('heading', { name: 'コメント' }).nextElementSibling).toBe(comments.getByRole('button', { name: 'コメントを送れるブラウザやアプリについて' }))
    expect(comments.getByText(/^書いた言葉はチームのエージェントに届くため/)).toHaveAttribute('data-slot', 'info-content')
  })

  it('keeps the line under the box, once words are written, where the team is known to take none from this browser', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: nodeTaking(['hardware']), enrolled: true })
    const comments = await openComments()
    const field = comments.getByRole('textbox')
    expect(inSight(comments)).toEqual([])
    await user.type(field, 'Ship it on Friday')
    await waitFor(() => expect(inSight(comments)).toHaveLength(1))
    expect(inSight(comments)[0]).toHaveClass('hint')
    // It is said, and changes nothing of what can be pressed.
    expect(comments.getByRole('button', { name: 'Send a comment' })).toBeEnabled()
    expect(comments.getByRole('button', { name: ABOUT })).toBeInTheDocument()
    await user.clear(field)
    expect(inSight(comments)).toEqual([])
  })

  it('has no line under the box where the team takes words from this browser', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: nodeTaking(['hardware', 'file']), enrolled: true })
    const comments = await openComments()
    await user.type(comments.getByRole('textbox'), 'Ship it on Friday')
    await waitFor(() => expect(currentQueryClient().getQueryState(CONVERSATIONS_KEY)?.status).toBe('success'))
    expect(inSight(comments)).toEqual([])
  })

  it('has no mark where the comments are only read, with no box to write one', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const comments = await openComments(QUESTION)
    expect(comments.getByRole('heading', { name: 'Comments' })).toBeInTheDocument()
    expect(comments.queryByRole('textbox')).toBeNull()
    expect(comments.queryByRole('button', { name: ABOUT })).toBeNull()
  })
})
