import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const QUESTION = 'Which database should the app use in production?'

describe('taking a choice back before deciding', () => {
  it('clears the chosen option when it is pressed again, and the button that decides is gone again, as before anything was chosen', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const approve = (await openDecide()).getByRole('checkbox', { name: /Approve/ })
    expect(approve).not.toBeChecked()
    expect(screen.queryByRole('button', { name: /^Decide with/ })).toBeNull()

    await user.click(approve)
    expect(approve).toBeChecked()
    expect(screen.getByRole('button', { name: 'Decide with “Approve”' })).toBeEnabled()

    await user.click(approve)
    expect(approve).not.toBeChecked()
    expect(screen.getByRole('checkbox', { name: /Reject/ })).not.toBeChecked()
    expect(screen.queryByRole('button', { name: /^Decide with/ })).toBeNull()
  })

  it('moves the choice, and does not clear it, when another option is pressed', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('checkbox', { name: /Reject/ }))
    expect(screen.getByRole('checkbox', { name: /Approve/ })).not.toBeChecked()
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
  })

  it('clears it with the chosen option’s number key too, and the key picks it again after that', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const reject = (await openDecide()).getByRole('checkbox', { name: /Reject/ })
    await user.keyboard('2')
    expect(reject).toBeChecked()
    await user.keyboard('2')
    expect(reject).not.toBeChecked()
    expect(screen.queryByRole('button', { name: /^Decide with/ })).toBeNull()
    await user.keyboard('2')
    expect(reject).toBeChecked()
  })

  it('moves the choice with the key of another option, and clears it with that option’s key', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await user.keyboard('1')
    await openDecide()
    await user.keyboard('2')
    expect(screen.getByRole('checkbox', { name: /Approve/ })).not.toBeChecked()
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
    await user.keyboard('2')
    expect(screen.getByRole('checkbox', { name: /Reject/ })).not.toBeChecked()
  })

  it('is a toggle for the keyboard too: Space on the focused option chooses it and clears it', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const approve = (await openDecide()).getByRole('checkbox', { name: /Approve/ })
    approve.focus()
    await user.keyboard(' ')
    expect(approve).toBeChecked()
    await user.keyboard(' ')
    expect(approve).not.toBeChecked()
  })

  it('sends what is chosen after it was cleared and chosen again, and never a choice that was taken back', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Reject”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'reject' })
  })

  it('leaves a question with nothing to reply with once its option is cleared and nothing is written', async () => {
    const user = userEvent.setup()
    renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.click((await openDecide(QUESTION)).getByRole('checkbox', { name: /SQLite/ }))
    expect(screen.getByRole('button', { name: 'Reply with “SQLite”' })).toBeEnabled()
    await user.click(screen.getByRole('checkbox', { name: /SQLite/ }))
    expect(screen.getByRole('checkbox', { name: /SQLite/ })).not.toBeChecked()
    expect((await openDecide()).getByRole('button', { name: 'Reply' })).toBeDisabled()
  })

  it('keeps the words written when the option is cleared, and a comment can still be sent without it', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not yet.')
    await user.click(screen.getByRole('checkbox', { name: /Approve/ }))
    expect(screen.queryByRole('button', { name: /^Decide with/ })).toBeNull()
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('Not yet.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'Not yet.' })
    expect(node.decisions()[0]?.choice ?? null).toBeNull()
  })
})
