import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { deviceIdOf } from '@/shared/public-key'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const arrival = vi.hoisted(() => ({ fails: true }))
vi.mock('./RenameForm', () => ({
  get RenameForm() {
    if (arrival.fails) throw new Error('the form did not arrive')
    return () => <form aria-label="the form" />
  },
}))
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('same') }))

const other = await deviceKeyOf(await generateKeyPair())

it('says that the form to rename a device did not come only once it was pressed for, leaves the rest of the row, and opens it at the next try', async () => {
  const user = userEvent.setup()
  const laptop = { id: deviceIdOf(other.pairingCode), label: 'Work laptop', publicKey: other.publicKey }
  renderApp({ path: '/devices', node: createTestNode({ deviceRename: true, devices: [laptop] }), enrolled: true })
  const pencil = await screen.findByRole('button', { name: 'Rename Work laptop' })
  expect(screen.queryByText('This part could not be loaded.')).not.toBeInTheDocument()
  await user.click(pencil)
  expect(await screen.findByText('This part could not be loaded.', undefined, { timeout: 6000 })).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Remove Work laptop' })).toBeInTheDocument()
  arrival.fails = false
  await user.click(screen.getByRole('button', { name: 'Load again' }))
  expect(await screen.findByRole('form', { name: 'the form' })).toBeInTheDocument()
})
