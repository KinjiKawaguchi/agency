import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { ja } from '@/i18n/ja'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'
const QUESTION = 'Which database should the app use in production?'

const dialog = () => screen.findByRole('alertdialog', { name: 'Send this?' })

describe('the confirmation before deciding', () => {
  it('says back what is about to be signed, and sends it only when it is confirmed', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    expect(sheet).toHaveTextContent(PROPOSAL)
    expect(sheet).toHaveTextContent('App')
    expect(sheet).toHaveTextContent('You chose “Approve”.')
    expect(sheet).toHaveTextContent('Note: Start next week.')
    // What is signed, where, and that it is final stand in sight.
    expect(within(sheet).getByText(/^It is signed in this browser, then sent to the team’s node\. It cannot be taken back once signed\./).closest('[data-slot="info-content"]')).toBeNull()
    expect(node.decisions()).toHaveLength(0)
    // Red is for what takes something away.
    expect(within(sheet).getByRole('button', { name: 'Sign and send' })).not.toHaveClass('bg-destructive')
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Start next week.' })
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('keeps what it says back when a number key is pressed under it, the chosen option’s number too', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    await user.keyboard('1')
    await user.keyboard('2')
    expect(sheet).toHaveTextContent('You chose “Approve”.')
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve' })
  })

  it('holds j and k: the request it is about stays the open one', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    await user.keyboard('j')
    expect(sheet).toHaveTextContent(PROPOSAL)
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL, hidden: true })).toBeInTheDocument()
    expect(document.querySelector('.inbox-item h2')).toHaveTextContent(PROPOSAL)
  })

  it('puts the focus on the button that signs, so that Enter sends and does not close', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const send = within(await dialog()).getByRole('button', { name: 'Sign and send' })
    await waitFor(() => expect(send).toHaveFocus())
  })

  it('sends nothing when it is cancelled, by its button or by Escape, and keeps what was picked and written', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Wait.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    await openDecide()
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await dialog()
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(node.decisions()).toHaveLength(0)
    await openDecide()
    expect(screen.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Wait.')
  })

  it('is left by a press outside it, which sends nothing, and not by a press inside it', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    fireEvent.mouseDown(within(await dialog()).getByText('You chose “Approve”.'))
    expect(screen.getByRole('alertdialog')).toBeInTheDocument()
    fireEvent.mouseDown(document.body)
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(node.decisions()).toHaveLength(0)
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  })

  it('is asked each time until it is turned off, and "do not ask again" turns it off for the next decision', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    // The next request asks again: the first was not turned off.
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.click((await openDecide(QUESTION)).getByRole('checkbox', { name: /SQLite/ }))
    await user.click(screen.getByRole('button', { name: 'Reply with “SQLite”' }))
    const sheet = await dialog()
    await user.click(within(sheet).getByRole('checkbox', { name: /Do not ask again/ }))
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(2))
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBe('off')
    // Now a decision is signed and sent when the button is pressed.
    const box = await openDecide(PENDING)
    await user.type(box.getByRole('textbox', { name: 'Your answer' }), 'Drop it.')
    await user.click(box.getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(3))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('has a comment sent at once, as it decides nothing', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.type((await openComments()).getByRole('textbox', { name: 'Comment' }), 'A question first.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('says only a comment is sent when a question is replied to with words alone', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    const box = await openDecide(QUESTION)
    await user.type(box.getByRole('textbox', { name: /^Reply/ }), 'It depends on the budget.')
    await user.click(box.getByRole('button', { name: 'Reply' }))
    expect(await dialog()).toHaveTextContent('Only a comment is sent.')
    expect(node.decisions()).toHaveLength(0)
  })

  it('is asked for by the keys as it is by the button', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await dialog()
    expect(node.decisions()).toHaveLength(0)
  })

  it('is one value with the switch of the settings, which turns it back on', async () => {
    const user = userEvent.setup()
    window.localStorage.setItem('agency.inbox.confirmBefore', 'off')
    renderApp({ confirmBefore: false, path: '/settings?item=look' })
    const switchOf = async () => screen.findByRole('switch', { name: 'Confirm before sending' })
    expect(await switchOf()).not.toBeChecked()
    await user.click(await switchOf())
    expect(await switchOf()).toBeChecked()
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBeNull()
  })

  it('says it is asked every time until the choice below is made, and that choice sits below the sentence', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    const sentence = within(sheet).getByText(/This is asked every time you decide, until you choose below not to be asked again\./)
    expect(sheet).not.toHaveTextContent('first time')
    const skip = within(sheet).getByRole('checkbox', { name: /Do not ask again/ })
    expect(sentence.compareDocumentPosition(skip) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('says the same in Japanese: every time, until the choice below is made', () => {
    expect(ja.desk.inbox.confirm.hint).toContain('この確認は、下で表示しないことを選ぶまで、決めるたびに出ます。')
    expect(ja.desk.inbox.confirm.hint).not.toContain('最初の 1 回')
  })
})
