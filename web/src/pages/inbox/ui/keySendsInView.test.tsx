import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// Cmd or Ctrl and Enter signs and sends only what is in view: with its place closed the press opens it, and the next one sends.

const PROPOSAL_KEY = 'acme:app:r-20261124-113000-c3d4'
const QUESTION = 'Which database should the app use in production?'
const QUESTION_KEY = 'acme:app:r-20261124-110000-a1b2'

type Drafts = readonly (readonly [string, { text: string; choice: string | null }])[]

/** What an earlier visit left picked and written. */
const keep = (drafts: Drafts): void => window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify(drafts))
const pressKey = (user: ReturnType<typeof userEvent.setup>) => user.keyboard('{Meta>}{Enter}{/Meta}')
/** Time for a decision that should not be there to be signed and kept. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 150))
const openMenu = async () => within(await screen.findByRole('group', { name: 'Options' }))

describe('the key that sends, with its place closed', () => {
  it('opens the menu on the option picked earlier and signs nothing, and the next press decides', async () => {
    keep([[PROPOSAL_KEY, { text: 'Fine.', choice: 'approve' }]])
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
    await pressKey(user)
    expect((await openMenu()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByRole('button', { name: 'Decide with “Approve”' })).toBeVisible()
    await settle()
    expect(node.envelopes()).toHaveLength(0)
    await pressKey(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Fine.' })
  })

  it('does not take a key held down for the next press', async () => {
    keep([[PROPOSAL_KEY, { text: '', choice: 'approve' }]])
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    fireEvent.keyDown(document.body, { key: 'Enter', metaKey: true })
    await openMenu()
    fireEvent.keyDown(document.body, { key: 'Enter', metaKey: true, repeat: true })
    await settle()
    expect(node.envelopes()).toHaveLength(0)
  })

  it('opens the menu first with the confirmation on too, and asks at the next press', async () => {
    keep([[PROPOSAL_KEY, { text: '', choice: 'approve' }]])
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await screen.findByRole('article')
    await pressKey(user)
    await openMenu()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    await pressKey(user)
    expect(await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })).toBeInTheDocument()
    expect(node.envelopes()).toHaveLength(0)
  })

  it('opens the menu on the answer written to a question, and the next press replies', async () => {
    keep([[QUESTION_KEY, { text: 'It depends.', choice: null }]])
    const user = userEvent.setup()
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await screen.findByRole('heading', { level: 2, name: QUESTION })
    await pressKey(user)
    expect(await screen.findByRole('textbox', { name: /^Reply/ })).toHaveValue('It depends.')
    await settle()
    expect(node.envelopes()).toHaveLength(0)
    await pressKey(user)
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
  })

  it('opens the comments on words kept as a comment and sends nothing, and the next press sends them', async () => {
    keep([[PROPOSAL_KEY, { text: 'Can we wait?', choice: null }]])
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await pressKey(user)
    const comments = within(await screen.findByRole('complementary', { name: 'Comments' }))
    expect(comments.getByRole('textbox', { name: 'Comment' })).toHaveValue('Can we wait?')
    await settle()
    expect(node.envelopes()).toHaveLength(0)
    await pressKey(user)
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: 'Can we wait?' })
  })

  it('opens the menu, and signs nothing, where an option is picked and only the comments are open', async () => {
    keep([[PROPOSAL_KEY, { text: 'Can we wait?', choice: 'approve' }]])
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await openComments()
    await pressKey(user)
    expect((await openMenu()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    await settle()
    expect(node.envelopes()).toHaveLength(0)
  })

  it('sends at the first press what is in view', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await pressKey(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })
})
