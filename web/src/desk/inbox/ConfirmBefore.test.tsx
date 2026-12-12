import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { ja } from '../../i18n/ja'
import { renderApp } from '../../test/render'

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'

const dialog = () => screen.findByRole('dialog', { name: 'Send this?' })

describe('the confirmation before deciding', () => {
  it('says back what is about to be signed, and sends it only when it is confirmed', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Start next week.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    expect(sheet).toHaveTextContent(PROPOSAL)
    expect(sheet).toHaveTextContent('App')
    expect(sheet).toHaveTextContent('You chose “Approve”.')
    expect(sheet).toHaveTextContent('Note: Start next week.')
    expect(sheet).toHaveTextContent('It cannot be taken back once signed.')
    expect(node.decisions()).toHaveLength(0)
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Start next week.' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('keeps what it says back when a number key is pressed under it, the chosen option’s number too', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await dialog()
    await user.keyboard('1')
    await user.keyboard('2')
    expect(sheet).toHaveTextContent('You chose “Approve”.')
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve' })
  })

  it('puts the focus on the button that signs, so that Enter sends and does not close', async () => {
    const user = userEvent.setup()
    renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    expect(within(await dialog()).getByRole('button', { name: 'Sign and send' })).toHaveFocus()
  })

  it('sends nothing when it is cancelled, by its button or by Escape, and keeps what was picked and written', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Wait.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await dialog()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
    expect(screen.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Wait.')
  })

  it('is asked each time until it is turned off, and "do not ask again" turns it off for the next decision', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(within(await dialog()).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    // The next request asks again: the first was not turned off.
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.click(await screen.findByRole('checkbox', { name: /SQLite/ }))
    await user.click(screen.getByRole('button', { name: 'Reply with “SQLite”' }))
    const sheet = await dialog()
    await user.click(within(sheet).getByRole('checkbox', { name: /Do not ask again/ }))
    await user.click(within(sheet).getByRole('button', { name: 'Sign and send' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(2))
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBe('off')
    // Now a decision is signed and sent when the button is pressed.
    await user.type(await screen.findByRole('textbox', { name: /^Your answer/ }), 'Drop it.')
    await user.click(screen.getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(3))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('has a comment sent at once, as it decides nothing', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.type(await screen.findByRole('textbox', { name: /^Comment/ }), 'A question first.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('says only a comment is sent when a question is replied to with words alone', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.type(await screen.findByRole('textbox', { name: /^Reply/ }), 'It depends on the budget.')
    await user.click(screen.getByRole('button', { name: 'Reply' }))
    expect(await dialog()).toHaveTextContent('Only a comment is sent.')
    expect(node.decisions()).toHaveLength(0)
  })

  it('is asked for by the keys as it is by the button', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await dialog()
    expect(node.decisions()).toHaveLength(0)
  })

  it('is one value with the switch of the settings, which turns it back on', async () => {
    const user = userEvent.setup()
    window.localStorage.setItem('agency.inbox.confirmBefore', 'off')
    renderApp({ confirmBefore: false, path: '/settings?item=confirm' })
    const switchOf = async () => screen.findByRole('switch', { name: /Ask for a confirmation before deciding/ })
    expect(await switchOf()).not.toBeChecked()
    expect(screen.getByText('Pressing Decide signs and sends at once, except after you have read a changed explanation: then the confirmation is asked anyway.')).toBeInTheDocument()
    await user.click(await switchOf())
    expect(await switchOf()).toBeChecked()
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBeNull()
    expect(screen.getByText('Pressing Decide shows a confirmation.')).toBeInTheDocument()
  })

  it('says in Japanese too that a changed explanation that was read is confirmed whatever the setting says', async () => {
    window.localStorage.setItem('agency.inbox.confirmBefore', 'off')
    renderApp({ confirmBefore: false, path: '/settings?item=confirm', locale: 'ja' })
    expect(await screen.findByText('「決める」を押した瞬間に、署名して送ります。ただし、書き直された説明を読んだあとは、この設定にかかわらず確認が出ます。')).toBeInTheDocument()
  })

  it('says it is asked every time until the choice below is made, and that choice sits below the sentence', async () => {
    const user = userEvent.setup()
    renderApp({ confirmBefore: true })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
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
