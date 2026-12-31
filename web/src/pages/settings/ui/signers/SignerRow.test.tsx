import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { createApiClient } from '@/api/client'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore, renderApp } from '@/test/render'
import { TEST_DEVICE, TEST_DEVICE_ID, testKeyStore } from '@/test/testDevice'

const LAPTOP = { id: 'd-dbc298251c51', label: 'Work laptop', publicKey: `${'L'.repeat(43)}=`, custody: 'browser' as const }
const own = { id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, custody: 'browser' as const }
const nodeWith = (...devices: NonNullable<Parameters<typeof createMockNode>[0]>['devices'] & object) => createMockNode({ devices, deviceRename: true })
const show = (node: ReturnType<typeof createMockNode>) => renderApp({ path: '/devices', node, keyStore: testKeyStore() })
const rowOf = async (label: string) => within((await screen.findByRole('button', { name: `About ${label}` })).closest('li') as HTMLElement)

describe('the line of a browser or an app that signs', () => {
  it('keeps what is known of it behind its ⓘ, and the code of this browser with it', async () => {
    show(nodeWith(own, LAPTOP))
    const here = await rowOf('Browser')
    expect(here.getByText('this device')).toBeInTheDocument()
    expect(within(here.getByRole('dialog', { hidden: true })).getByLabelText('Pairing code of this device')).toHaveTextContent(TEST_DEVICE.pairingCode)
    const laptop = await rowOf('Work laptop')
    expect(laptop.getByText(LAPTOP.id)).toBeInTheDocument()
    expect(laptop.queryByText('this device')).not.toBeInTheDocument()
    expect(laptop.queryByLabelText('Pairing code of this device')).not.toBeInTheDocument()
  })

  it('says in one line why the only one cannot be removed, and offers no button for it', async () => {
    show(nodeWith(own))
    const here = await rowOf('Browser')
    expect(here.getByText('It is the only one, so it cannot be removed.')).toBeInTheDocument()
    expect(here.queryByRole('button', { name: 'Remove Browser' })).not.toBeInTheDocument()
  })

  it('opens the name’s field in the line, and gives the focus back to the pencil when it closes', async () => {
    const user = userEvent.setup()
    show(nodeWith(own, LAPTOP))
    const pencil = await screen.findByRole('button', { name: 'Rename Work laptop' })
    expect(pencil).toHaveAttribute('aria-expanded', 'false')
    await user.click(pencil)
    expect(pencil).toHaveAttribute('aria-expanded', 'true')
    // Another press does not close it: only Cancel does, which waits for a save that is on its way.
    await user.click(pencil)
    expect(pencil).toHaveAttribute('aria-expanded', 'true')
    expect(await (await rowOf('Work laptop')).findByRole('textbox', { name: 'Name' })).toHaveValue('Work laptop')
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('textbox', { name: 'Name' })).not.toBeInTheDocument()
    expect(pencil).toHaveFocus()
  })
})

describe('what the page has at a time', () => {
  it('has the requests only while one waits, above the list', async () => {
    const node = nodeWith(own)
    const { unmount } = show(node)
    await rowOf('Browser')
    expect(screen.queryByRole('heading', { name: 'Waiting for your approval' })).not.toBeInTheDocument()
    unmount()
    const other = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Phone', publicKey: other.publicKey, custody: 'hardware' })
    show(node)
    const waiting = await screen.findByRole('heading', { name: 'Waiting for your approval' })
    expect(waiting.compareDocumentPosition(screen.getByRole('heading', { name: 'Added devices' }))).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
    expect(screen.getByRole('heading', { name: /Phone asks to be added/ })).toBeInTheDocument()
    expect(screen.getByText('It also needs the signature of the root key’s node.')).toBeInTheDocument()
  })

  it('has this browser alone, and no list, until it is added', async () => {
    renderApp({ path: '/devices', node: nodeWith(LAPTOP), enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('heading', { name: /This device is not added yet/ })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Added devices' })).not.toBeInTheDocument()
    expect(screen.queryByText('Work laptop')).not.toBeInTheDocument()
  })
})
