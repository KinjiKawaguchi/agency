import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode, TEST_DEVICE_ID } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/device/deviceKey'
import { deviceIdOf } from '@/device/fingerprint'

const other = await deviceKeyOf(await generateKeyPair())
const tablet = await deviceKeyOf(await generateKeyPair())
const OTHER_ID = deviceIdOf(other.pairingCode)
const TABLET_ID = deviceIdOf(tablet.pairingCode)
const laptop = { id: OTHER_ID, label: 'Work laptop', publicKey: other.publicKey }
const spare = { id: TABLET_ID, label: 'Tablet', publicKey: tablet.publicKey }
const JSON_HEADERS = { 'content-type': 'application/json' }

const withLaptop = (options: Parameters<typeof createTestNode>[0] = {}) => createTestNode({ deviceRename: true, devices: [laptop], ...options })
const inTwoOrgs = (options: Parameters<typeof createTestNode>[0] = {}) => createTestNode({ deviceRename: true, deviceOrgs: ['acme', 'club'], devices: [laptop, spare], ...options })

const listedBy = async (node: ReturnType<typeof createTestNode>): Promise<Array<[string, string[]]>> =>
  (await createApiClient((request) => node.handle(request)).devices()).orgs.map((one) => [one.org, one.devices.map((device) => device.label)])

/** The node as a browser sees it, except that this browser is not added in `unsignedIn`, and that the node answers a change for `failIn` with an error. */
const clientOf = (node: ReturnType<typeof createTestNode>, { unsignedIn, failIn, failWith = { status: 502, error: 'The root node does not answer.' } }: { unsignedIn?: string; failIn?: string; failWith?: { status: number; error: string } }) =>
  createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/devices/changes' && request.method === 'POST' && failIn !== undefined) {
      const signed = (await request.clone().json()) as { body: { org: string } }
      if (signed.body.org === failIn) return new Response(JSON.stringify({ error: failWith.error }), { status: failWith.status, headers: JSON_HEADERS })
    }
    const reply = await node.handle(request)
    if (path !== '/api/devices' || request.method !== 'GET' || unsignedIn === undefined) return reply
    const list = (await reply.json()) as { orgs: Array<{ org: string; devices: Array<{ id: string }> }> }
    return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => (org.org === unsignedIn ? { ...org, devices: org.devices.filter((one) => one.id !== TEST_DEVICE_ID) } : org)) }), { headers: JSON_HEADERS })
  })

const nameField = async (user: ReturnType<typeof userEvent.setup>, label: string, typed: string): Promise<void> => {
  await user.click(await screen.findByRole('button', { name: `Rename ${label}` }))
  const field = await screen.findByLabelText('Name')
  expect(field).toHaveValue(label)
  await user.clear(field)
  if (typed !== '') await user.type(field, typed)
}

const save = async (user: ReturnType<typeof userEvent.setup>, name = 'Save'): Promise<void> => {
  const button = await screen.findByRole('button', { name })
  await waitFor(() => expect(button).toBeEnabled())
  await user.click(button)
}

describe('renaming one of the account’s devices', () => {
  it('offers no rename to a node that does not list the capability', async () => {
    renderApp({ path: '/devices', node: withLaptop({ deviceRename: false }), enrolled: true })
    await screen.findByRole('button', { name: 'Remove Work laptop' })
    expect(screen.queryByRole('button', { name: /^Rename / })).not.toBeInTheDocument()
  })

  it('asks for the name with the current one in the field, and changes nothing until it is saved', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it('renames it when saved, as this browser signs it, and the row shows the name the node lists', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Work laptop', '  Kitchen tablet ')
    await save(user)
    expect(await screen.findByText('Renamed to Kitchen tablet.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Kitchen tablet']]])
    expect(await screen.findByRole('button', { name: 'Rename Kitchen tablet' })).toBeInTheDocument()
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
  })

  it('renames this browser’s own device too', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Browser', 'Desk browser')
    await save(user)
    expect(await screen.findByText('Renamed to Desk browser.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Desk browser', 'Work laptop']]])
  })

  it('sends the rename to every org that lists the device, one change each', async () => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    expect(await screen.findByText('Renamed to Kitchen tablet.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([
      ['acme', ['Browser', 'Kitchen tablet', 'Tablet']],
      ['club', ['Browser', 'Kitchen tablet', 'Tablet']],
    ])
    expect(screen.queryByText(/still has its old name/)).not.toBeInTheDocument()
  })

  it('says which orgs still give the old name when this browser is not added in one of them, and does not ask the node there', async () => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, client: clientOf(node, { unsignedIn: 'club' }), enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    expect(await screen.findByText('Renamed to Kitchen tablet in acme.')).toBeInTheDocument()
    expect(await screen.findByText('This browser is not added in club, so it cannot sign the new name there.')).toBeInTheDocument()
    expect(await screen.findByText('It still has its old name in club.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([
      ['acme', ['Browser', 'Kitchen tablet', 'Tablet']],
      ['club', ['Browser', 'Work laptop', 'Tablet']],
    ])
  })

  it('says which orgs still give the old name when the node refuses or cannot be asked in one of them, and still renames in the others', async () => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, client: clientOf(node, { failIn: 'acme' }), enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    expect(await screen.findByText('Renamed to Kitchen tablet in club.')).toBeInTheDocument()
    expect(await screen.findByText('Could not rename it in acme: The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
    expect(await screen.findByText('It still has its old name in acme.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([
      ['acme', ['Browser', 'Work laptop', 'Tablet']],
      ['club', ['Browser', 'Kitchen tablet', 'Tablet']],
    ])
  })

  it.each([
    { status: 403, error: 'Not yours.', says: 'Could not rename it in acme: The node does not allow this.' },
    { status: 404, error: 'No such device.', says: 'Could not rename it in acme: It is no longer there. Open the page again to check.' },
    { status: 409, error: 'A change of this device is already held.', says: 'Could not rename it in acme: The node did not accept it: “A change of this device is already held.”' },
  ])('says an org’s failure the way the removal does, by what the node answered ($status), and quotes its reason only for a refusal of the change', async ({ status, error, says }) => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, client: clientOf(node, { failIn: 'acme', failWith: { status, error } }), enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    expect(await screen.findByText(says)).toBeInTheDocument()
    if (status !== 409) expect(screen.queryByText(new RegExp(error))).not.toBeInTheDocument()
  })

  it('keeps saying that the orgs give different names after the screen is read again', async () => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, client: clientOf(node, { unsignedIn: 'club' }), enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    expect(await screen.findByText('Its name differs between orgs: Kitchen tablet in acme; Work laptop in club.')).toBeInTheDocument()
  })

  it('says the rename is held for the root key’s node when a key kept worse than the device’s renames it, and does not say it is done', async () => {
    const user = userEvent.setup()
    const phone = { id: OTHER_ID, label: 'Work phone', publicKey: other.publicKey, custody: 'hardware' as const }
    const node = createTestNode({ deviceRename: true, deviceCustody: 'browser', devices: [phone] })
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Work phone', 'Kitchen phone')
    await save(user)
    expect(await screen.findByText(/The new name is sent; it takes effect once the root key’s node signs it: run agency root-sign there\./)).toBeInTheDocument()
    expect(await screen.findByText('It still has its old name in acme.')).toBeInTheDocument()
    expect(screen.queryByText(/^Renamed to/)).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work phone']]])
  })

  it('renames a device kept as well as the signer’s key at once', async () => {
    const user = userEvent.setup()
    const phone = { id: OTHER_ID, label: 'Work phone', publicKey: other.publicKey, custody: 'hardware' as const }
    const node = createTestNode({ deviceRename: true, deviceCustody: 'hardware', devices: [phone] })
    renderApp({ path: '/devices', node, enrolled: true })
    await nameField(user, 'Work phone', 'Kitchen phone')
    await save(user)
    expect(await screen.findByText('Renamed to Kitchen phone.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Kitchen phone']]])
  })

  it('refuses an empty name and one of more than 80 characters, with Save disabled', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: withLaptop(), enrolled: true })
    await nameField(user, 'Work laptop', '')
    expect(await screen.findByText('Write a name.')).toBeInTheDocument()
    expect(screen.getByLabelText('Name')).toHaveAccessibleDescription('Write a name.')
    expect(screen.getByLabelText('Name')).toBeInvalid()
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    await user.click(screen.getByLabelText('Name'))
    await user.paste('a'.repeat(81))
    expect(await screen.findByText('Use at most 80 characters.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    await user.clear(screen.getByLabelText('Name'))
    await user.paste('a'.repeat(80))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled())
  })

  it('sends nothing when the name is submitted with Enter while it has a problem', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/changes') throw new Error('a change was sent')
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await nameField(user, 'Work laptop', '')
    await user.type(screen.getByLabelText('Name'), '{Enter}')
    expect(await screen.findByText('Write a name.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it('says the device is no longer listed when it was removed after the field was opened, and sends nothing', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    let isGone = false
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (request.method === 'POST' && path === '/api/devices/changes') throw new Error('a change was sent')
      const reply = await node.handle(request)
      if (!isGone || path !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ devices: Array<{ id: string }> }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => one.id !== OTHER_ID) })) }), { headers: JSON_HEADERS })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    const button = await screen.findByRole('button', { name: 'Save' })
    await waitFor(() => expect(button).toBeEnabled())
    isGone = true
    await user.click(button)
    expect(await screen.findByText('Could not rename the device: This device is no longer listed.')).toBeInTheDocument()
  })

  it('says under the field why it could not be saved, offers to save again, and says no more of it once the name is changed', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    let isFailing = false
    const client = createApiClient(async (request) => {
      if (isFailing && request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/changes') {
        isFailing = false
        return new Response(JSON.stringify({ error: 'busy' }), { status: 503, headers: JSON_HEADERS })
      }
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled())
    isFailing = true
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(await screen.findByText('Could not rename it in acme: The node could not answer just now. Try again in a moment.')).toHaveAttribute('role', 'alert')
    expect(screen.getByLabelText('Name')).toHaveValue('Kitchen tablet')
    expect(await screen.findByRole('button', { name: 'Save again' })).toBeEnabled()
    await user.type(screen.getByLabelText('Name'), ' 2')
    expect(screen.queryByText(/^Could not rename it/)).not.toBeInTheDocument()
    await user.click(await screen.findByRole('button', { name: 'Save' }))
    expect(await screen.findByRole('button', { name: 'Rename Kitchen tablet 2' })).toBeInTheDocument()
  })

  it('still says why the node refused the name when the list read again no longer has the device', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    let isGone = false
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path === '/api/devices/changes') {
        isGone = true
        return new Response(JSON.stringify({ error: 'busy' }), { status: 503, headers: JSON_HEADERS })
      }
      const reply = await node.handle(request)
      if (!isGone || path !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ devices: Array<{ id: string }> }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => one.id !== OTHER_ID) })) }), { headers: JSON_HEADERS })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await nameField(user, 'Work laptop', 'Kitchen tablet')
    await save(user)
    await waitFor(() => expect(screen.queryByLabelText('Name')).not.toBeInTheDocument())
    // The row folds away first, and what it said is then said as a notice.
    expect(await screen.findByText('Could not rename it in acme: The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
  })

  it('has nothing to save while the name is the one every org gives already', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: withLaptop(), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Rename Work laptop' }))
    expect(await screen.findByLabelText('Name')).toHaveValue('Work laptop')
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
  })

  it('says, with no button, that a device is listed only where this browser cannot sign', async () => {
    const node = inTwoOrgs()
    // This browser is added in acme, and the laptop is listed in club only.
    const client = createApiClient(async (request) => {
      const reply = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ org: string; devices: Array<{ id: string }> }> }
      const kept = (org: string, id: string): boolean => (org === 'club' ? id !== TEST_DEVICE_ID : id !== OTHER_ID)
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => kept(org.org, one.id)) })) }), { headers: JSON_HEADERS })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    expect(await screen.findByText('This browser is not added in club, so it cannot sign the new name there.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Rename Work laptop' })).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    const user = userEvent.setup()
    const node = inTwoOrgs()
    renderApp({ path: '/devices', node, client: clientOf(node, { unsignedIn: 'club' }), enrolled: true, locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: 'Work laptopの名前を変える' }))
    const field = await screen.findByLabelText('名前')
    await user.clear(field)
    await user.type(field, '台所のタブレット')
    await save(user, '保存')
    expect(await screen.findByText('acmeで、名前を台所のタブレットに変えました。')).toBeInTheDocument()
    expect(await screen.findByText('このブラウザはclubに登録されていないため、そこでは新しい名前に署名できません。')).toBeInTheDocument()
    expect(await screen.findByText('clubでは、まだ元の名前のままです。')).toBeInTheDocument()
  })
})
