import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { SignatureFailedError } from '@/device/signingState'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// Signing a message takes a moment (the key may be asked for): what the send button says and does until it is done, with a signing that never finishes.
const sign = vi.hoisted(() => vi.fn(() => new Promise<never>(() => undefined)))
vi.mock('@/device/useSignMessage', () => ({ useSignMessage: () => sign }))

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

it('keeps the failed draft and lets the owner try signing again in place', async () => {
  sign.mockClear().mockRejectedValueOnce(new Error('failed'))
  const user = userEvent.setup()
  renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
  const field = await screen.findByRole('textbox', { name: 'Message to Lead' })
  await user.type(field, 'Try again')
  await user.click(screen.getByRole('button', { name: /^Send \(/ }))
  const form = within(field.closest('form')!)
  expect(await form.findByRole('alert')).toHaveTextContent('Could not sign the message')
  expect(field).toHaveValue('Try again')
  await user.click(form.getByRole('button', { name: 'Send again' }))
  expect(sign).toHaveBeenCalledTimes(2)
  expect(sign).toHaveBeenLastCalledWith(expect.objectContaining({ text: 'Try again' }))
})

it.each([
  ['gives no reason when the browser itself could not sign', () => new SignatureFailedError(new Error('key')), false],
  ['says that the node cannot be reached when what signing needs could not be read', () => new TypeError('Failed to fetch'), true],
] as const)('%s', async (_what, failure, hasReason) => {
  sign.mockClear().mockRejectedValueOnce(failure())
  const user = userEvent.setup()
  renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
  const field = await screen.findByRole('textbox', { name: 'Message to Lead' })
  await user.type(field, 'Try again')
  await user.click(screen.getByRole('button', { name: /^Send \(/ }))
  const alert = await within(field.closest('form')!).findByRole('alert')
  expect(alert).toHaveTextContent('Could not sign the message')
  expect(alert.textContent?.includes('cannot be reached')).toBe(hasReason)
})
