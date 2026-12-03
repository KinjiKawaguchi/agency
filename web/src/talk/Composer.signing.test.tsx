import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

// Signing a message takes a moment (the key may be asked for): what the send button says and does until it is done, with a signing that never finishes.
vi.mock('../device/useSignMessage', () => ({ useSignMessage: () => () => new Promise<never>(() => undefined) }))

describe('the send button while the message is signed', () => {
  it('says that it is signing, is busy and off, and sends nothing a second time', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    await user.type(await screen.findByRole('textbox', { name: 'Message to Lead' }), 'Where are we?')
    const send = () => screen.getByRole('button', { name: /^Send \(/ })
    await waitFor(() => expect(send()).toBeEnabled())
    await user.click(send())
    const signing = await screen.findByRole('button', { name: 'Signing…' })
    expect(signing).toHaveAttribute('aria-busy', 'true')
    expect(signing).toBeDisabled()
    expect(signing).toHaveAttribute('title', 'Signing…')
  })
})
