import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/device/deviceKey'
import { deviceIdOf } from '@/device/fingerprint'

// The pairing code of a device is worked out in the browser; here the test says when it is done, to see the confirmation before it is.
const codes = vi.hoisted(() => ({ isHeld: false, pending: new Map<string, (code: string) => void>() }))
vi.mock('@/device/fingerprint', async (original) => {
  const real = await original<typeof import('@/device/fingerprint')>()
  return { ...real, pairingCodeOf: (publicKey: string) => (codes.isHeld ? new Promise<string>((resolve) => codes.pending.set(publicKey, resolve)) : real.pairingCodeOf(publicKey)) }
})

const laptop = await deviceKeyOf(await generateKeyPair())
const tablet = await deviceKeyOf(await generateKeyPair())
const node = () =>
  createTestNode({
    devices: [
      { id: deviceIdOf(laptop.pairingCode), label: 'Work laptop', publicKey: laptop.publicKey },
      { id: deviceIdOf(tablet.pairingCode), label: 'Tablet', publicKey: tablet.publicKey },
    ],
  })

const removeButton = () => screen.getByRole('button', { name: 'Remove this device' })

/** Opens the confirmation of a device; the code of its pairing is held from this click on, and the rest of the page has its codes as always. */
async function askToRemove(user: ReturnType<typeof userEvent.setup>, label: string): Promise<void> {
  const button = await screen.findByRole('button', { name: `Remove ${label}` })
  codes.isHeld = true
  await user.click(button)
}

afterEach(() => {
  codes.isHeld = false
})

describe('the confirmation to remove a device, while what it names is being read', () => {
  it('says nothing of the pairing code and cannot be confirmed until the code is worked out, and then names the code of this device', async () => {
    const user = userEvent.setup()
    codes.pending.clear()
    renderApp({ path: '/devices', node: node(), enrolled: true })
    await askToRemove(user, 'Work laptop')
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(within(panel).queryByText(/pairing code/)).not.toBeInTheDocument()
    expect(removeButton()).toBeDisabled()
    await act(async () => codes.pending.get(laptop.publicKey)?.(laptop.pairingCode))
    expect(await within(panel).findByText(`Work laptop (pairing code ${laptop.pairingCode}) can never sign again.`)).toBeInTheDocument()
    await waitFor(() => expect(removeButton()).toBeEnabled())
  })

  it('names each device by its own code, not by the code of the one asked about before', async () => {
    const user = userEvent.setup()
    codes.pending.clear()
    renderApp({ path: '/devices', node: node(), enrolled: true })
    await askToRemove(user, 'Work laptop')
    await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    await act(async () => codes.pending.get(laptop.publicKey)?.(laptop.pairingCode))
    await user.click(await screen.findByRole('button', { name: 'Cancel' }))
    await askToRemove(user, 'Tablet')
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Tablet?' })
    expect(within(panel).queryByText(/pairing code/)).not.toBeInTheDocument()
    await act(async () => codes.pending.get(tablet.publicKey)?.(tablet.pairingCode))
    expect(await within(panel).findByText(`Tablet (pairing code ${tablet.pairingCode}) can never sign again.`)).toBeInTheDocument()
  })

  it('cannot be confirmed while the account is not read', async () => {
    const user = userEvent.setup()
    codes.pending.clear()
    const held = node()
    let isMeHeld = false
    const client = createApiClient((request) => (isMeHeld && new URL(request.url).pathname === '/api/me' ? new Promise<Response>(() => {}) : held.handle(request)))
    renderApp({ path: '/devices', node: held, enrolled: true, client })
    await askToRemove(user, 'Work laptop')
    await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    await act(async () => codes.pending.get(laptop.publicKey)?.(laptop.pairingCode))
    await waitFor(() => expect(removeButton()).toBeEnabled())
    isMeHeld = true
    await act(async () => {
      void currentQueryClient().resetQueries({ queryKey: ['me'] })
    })
    await waitFor(() => expect(removeButton()).toBeDisabled())
  })
})
