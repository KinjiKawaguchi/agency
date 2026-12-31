import { focusManager } from '@tanstack/react-query'
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, type ApiClient } from '@/api/client'
import type { Transport } from '@/api/calls/transport'
import type { DeviceChangeCalls } from '@/api/calls/deviceChanges'
import { createMockNode } from '@/mock/node'
import { DEVICES_KEY, DEVICES_LIVE_MS, POLL_MS } from '@/api/queries'
import { currentQueryClient, memoryKeyStore, refreshQueries, renderApp } from '@/test/render'
import { slowDeviceListAfterRequest } from '@/test/slowNode'
import { createTestNode } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair, type DeviceKey } from '@/device/deviceKey'
import { settledDeviceKey } from '@/device/useDeviceKey'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const CODE = /^[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}$/

/** The key this test's browser holds, as the page sees it. */
async function browserKey(store: ReturnType<typeof memoryKeyStore>): Promise<DeviceKey> {
  const held = await settledDeviceKey(store)
  if (held.status !== 'ready') throw new Error('no key')
  return held.key
}

/** What another device would do: ask the node to add it. */
async function otherDeviceAsks(node: ReturnType<typeof createMockNode>, label: string): Promise<DeviceKey> {
  const key = await deviceKeyOf(await generateKeyPair())
  await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label, publicKey: key.publicKey })
  return key
}

/** The client's `calls`, with each change a device sends counted: what the page sent, as against what it decided not to. */
function countingChanges(real: ApiClient, onSent: () => void): ApiClient['calls'] {
  return <T,>(feature: (transport: Transport) => T): T => {
    const made = real.calls(feature)
    if (feature !== (deviceChangeCalls as unknown)) return made
    const changes = made as unknown as DeviceChangeCalls
    return { ...changes, submitDeviceChange: (change: Parameters<DeviceChangeCalls['submitDeviceChange']>[0]) => (onSent(), changes.submitDeviceChange(change)) } as unknown as T
  }
}

describe('devices screen', () => {
  it('shows this device’s pairing code, and offers to add it while the node does not know it', async () => {
    renderApp({ path: '/devices', enrolled: false })
    expect((await screen.findByLabelText('Pairing code of this device')).textContent).toMatch(CODE)
    expect(await screen.findByRole('button', { name: 'Request registration' })).toBeInTheDocument()
    expect(screen.getByText('This device is not added yet')).toBeInTheDocument()
  })

  it('says in Japanese, too, that decisions and comments need a device, and how to add this one', async () => {
    renderApp({ path: '/devices', enrolled: false, locale: 'ja' })
    expect(await screen.findByText('登録すると、決定やコメントができるようになります。')).toBeInTheDocument()
  })

  it('shows the same code on a second visit, because the key is kept', async () => {
    const keyStore = memoryKeyStore()
    const first = renderApp({ path: '/devices', keyStore })
    const code = (await screen.findByLabelText('Pairing code of this device')).textContent
    first.unmount()
    renderApp({ path: '/devices', keyStore })
    expect((await screen.findByLabelText('Pairing code of this device')).textContent).toBe(code)
  })

  it('is reached from the settings’ entry, and is the current page there', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('link', { name: 'Settings' }))
    await user.click(await screen.findByRole('link', { name: 'Browsers and apps that sign' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Browsers and apps that sign' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Browsers and apps that sign' })).toHaveAttribute('aria-current', 'page')
  })

  it('asks the node to add this device with its public key and a name, then waits showing the same code', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, keyStore })
    const field = await screen.findByRole('textbox', { name: 'Name for this device' })
    await user.clear(field)
    await user.type(field, 'Work laptop')
    await user.click(screen.getByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText(/Waiting for you to approve this device/)).toBeInTheDocument()
    const key = await browserKey(keyStore)
    const { requests } = await createApiClient((request) => node.handle(request)).devices()
    expect(requests).toMatchObject([{ label: 'Work laptop', publicKey: key.publicKey, pairingCode: key.pairingCode }])
    expect(screen.getByLabelText('Pairing code of this device')).toHaveTextContent(key.pairingCode)
  })

  it('learns it was added when the node’s terminal confirms it, and then lists its devices', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, keyStore })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    await screen.findByText(/Waiting for you to approve this device/)
    expect(node.addDeviceFromTerminal((await browserKey(keyStore)).pairingCode)).toBe(true)
    await refreshQueries()
    expect(await screen.findByText('this device')).toBeInTheDocument()
    const list = within(within(screen.getByRole('main')).getByRole('list', { name: '' }))
    expect(list.getByText('Browser')).toBeInTheDocument()
    expect(list.getByText('this device')).toBeInTheDocument()
  })

  it('lists a device that asks, with its code to compare, and adds it only when the person says the codes match', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, keyStore })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    // The request is made once the click has been answered; the node can add the device only after it has it.
    await screen.findByText(/Waiting for you to approve this device/)
    expect(node.addDeviceFromTerminal((await browserKey(keyStore)).pairingCode)).toBe(true)
    await refreshQueries()
    await screen.findByText('this device')
    expect(screen.queryByText('Waiting for your approval')).not.toBeInTheDocument()

    const phone = await otherDeviceAsks(node, 'Phone')
    await refreshQueries()
    expect(await screen.findByLabelText('Pairing code of Phone')).toHaveTextContent(phone.pairingCode)
    expect(screen.getByText(/If they differ in any character, do not add it/)).toBeVisible()
    // Nothing is added until the person confirms.
    expect((await createApiClient((request) => node.handle(request)).devices()).orgs[0]?.devices).toHaveLength(1)

    await user.click(await screen.findByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText('Phone is added.')).toBeInTheDocument()
    const added = (await createApiClient((request) => node.handle(request)).devices()).orgs[0]?.devices.map((one) => one.label)
    expect(added).toEqual(['Browser', 'Phone'])
    await waitFor(() => expect(screen.queryByLabelText('Pairing code of Phone')).not.toBeInTheDocument())
  })

  it('cannot submit a second approval while a successful request is still listed', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let writes = 0
    const client = createApiClient(async (request) => {
      if (request.method !== 'POST' || new URL(request.url, 'http://mock.local').pathname !== '/api/devices/changes') return node.handle(request)
      writes += 1
      return Response.json({ outcome: 'applied' })
    })
    await otherDeviceAsks(node, 'Tablet')
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'The codes match: approve it' }))
    const done = await screen.findByRole('button', { name: 'Approved' })
    expect(done).toBeDisabled()
    expect(writes).toBe(1)
  })

  it('does not offer to approve a device until the account is known, since the change is signed for it', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => (release = resolve))
    const slowMe = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me') await gate
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, enrolled: true, client: slowMe })
    await otherDeviceAsks(node, 'Tablet')
    // Only the device list: the account's own read is held back on purpose, and waiting for it would wait for the release.
    await refreshQueries(DEVICES_KEY)
    expect(await screen.findByRole('button', { name: 'The codes match: approve it' })).toBeDisabled()
    await user.click(screen.getByRole('button', { name: 'The codes match: approve it' }))
    expect((await createApiClient((request) => node.handle(request)).devices()).requests).toHaveLength(1)
    release()
    await waitFor(() => expect(screen.getByRole('button', { name: 'The codes match: approve it' })).toBeEnabled())
  })

  it('makes a new key when the node says this browser’s key was removed, warns about every org, and asks again with the new key', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const removed = (await browserKey(keyStore)).publicKey
    const asked: string[] = []
    // The node refuses the removed key with its code, as a node that has it in an org's revoked list does, and takes any other.
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/requests') {
        const { publicKey } = (await request.clone().json()) as { publicKey: string }
        asked.push(publicKey)
        if (publicKey === removed) {
          return new Response(JSON.stringify({ error: 'this device\'s key was removed from acme', code: 'deviceKeyRevoked' }), { status: 409, headers: { 'content-type': 'application/json' } })
        }
      }
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, keyStore, client })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText(/This browser’s key was removed from an org of your account/)).toBeInTheDocument()
    expect(screen.getByText(/every org this browser was in has to add it again/)).toBeInTheDocument()
    expect(screen.queryByText(/Could not ask the node/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Request registration' })).not.toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Make a new key for this browser' }))
    await waitFor(async () => expect((await browserKey(keyStore)).publicKey).not.toBe(removed))
    const fresh = await browserKey(keyStore)
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText(/Waiting for you to approve this device/)).toBeInTheDocument()
    expect(asked).toEqual([removed, fresh.publicKey])
    expect(screen.getByLabelText('Pairing code of this device')).toHaveTextContent(fresh.pairingCode)
  })

  it('makes no new key for any other refusal of the request', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const held = (await browserKey(keyStore)).publicKey
    const client = createApiClient(async (request) =>
      request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/requests'
        ? new Response(JSON.stringify({ error: 'the device label is 1 to 80 characters', code: 'invalid' }), { status: 400, headers: { 'content-type': 'application/json' } })
        : node.handle(request),
    )
    renderApp({ path: '/devices', node, keyStore, client })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText(/Could not ask the node/)).toHaveAttribute('role', 'alert')
    expect(await screen.findByRole('button', { name: 'Ask again' })).toBeEnabled()
    expect(screen.queryByRole('button', { name: 'Make a new key for this browser' })).not.toBeInTheDocument()
    expect((await browserKey(keyStore)).publicKey).toBe(held)
  })

  it('says why when the node refuses to add the device', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    // The node refuses the change itself, so nothing depends on when the list is read again: the request stays on the screen until it is answered.
    const refusing = createApiClient(async (request) =>
      request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/changes'
        ? new Response(JSON.stringify({ error: 'The device is already added.' }), { status: 409, headers: { 'content-type': 'application/json' } })
        : node.handle(request),
    )
    renderApp({ path: '/devices', node, enrolled: true, client: refusing })
    expect(await screen.findByText('this device')).toBeInTheDocument()
    await otherDeviceAsks(node, 'Tablet')
    await refreshQueries()
    await user.click(await screen.findByRole('button', { name: 'The codes match: approve it' }))
    const refusal = 'Could not add the device. The node did not accept it: “The device is already added.”'
    expect(await screen.findByText(refusal, { selector: '.signers-error' })).toHaveAttribute('role', 'alert')
    expect(screen.getAllByText(refusal)).toHaveLength(1)
    expect(screen.getByText(/The code is the check: approve a device only when you are looking at it/)).toBeVisible()
    expect(await screen.findByRole('button', { name: 'The codes match: approve again' })).toBeEnabled()
    expect(screen.getByLabelText('Pairing code of Tablet')).toBeInTheDocument()
  })

  it('says so when this device is added to none of the orgs that lack the new one, and sends nothing', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const real = createApiClient((request) => node.handle(request))
    const mine = await browserKey(keyStore)
    await real.calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: mine.publicKey })
    node.addDeviceFromTerminal(mine.pairingCode)
    const phone = await otherDeviceAsks(node, 'Phone')
    // The phone is already in acme, where this device is added, and lacks only `lab`, where this device is not.
    const devices = async () => {
      const list = await real.devices()
      const added = { id: 'd-phone', label: 'Phone', publicKey: phone.publicKey, addedAt: '2026-11-24T12:00:00Z' }
      return { ...list, orgs: [{ org: 'acme', devices: [...(list.orgs[0]?.devices ?? []), added] }, { org: 'lab', devices: [] }] }
    }
    let sent = 0
    renderApp({ path: '/devices', node, keyStore, client: { ...real, devices, calls: countingChanges(real, () => { sent += 1 }) } })
    await user.click(await screen.findByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText(/^Could not add the device\. This device is not added to any organization that lacks the new one\./, { selector: '.signers-error' })).toBeInTheDocument()
    expect(sent).toBe(0)
  })

  it('says which part is missing when the browser cannot make device keys', async () => {
    const generateKey = vi.spyOn(crypto.subtle, 'generateKey').mockRejectedValue(new Error('NotSupportedError'))
    try {
      renderApp({ path: '/devices' })
      expect(await screen.findByRole('alert')).toHaveTextContent('This browser cannot sign.')
      expect(screen.getByText(/This browser cannot make device keys.*local address/)).toBeInTheDocument()
      expect(screen.getByText(/Secure page: .* · WebCrypto: yes · IndexedDB: /)).toBeInTheDocument()
    } finally {
      generateKey.mockRestore()
    }
  })

  it('tells an account with no device to approve it on the node’s machine, with the exact command for this node', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: createMockNode(), enrolled: false })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    const steps = within(await screen.findByText('Waiting for you to approve this device').then((heading) => heading.closest('.signers-card') as HTMLElement))
    expect(steps.getByText(/On the machine running your home node/)).toBeInTheDocument()
    expect(steps.getByText(/You can only approve this request on the machine/)).toBeInTheDocument()
    expect(steps.getByText('/usr/local/bin/agency --dir /var/agency device-add')).toBeInTheDocument()
    expect(steps.queryByText(/Approve it from one of your devices/)).not.toBeInTheDocument()
    expect(steps.getByText(/If one character differs, do not approve it/)).toBeInTheDocument()
  })

  it('tells an account that has a device to approve it from one of them, by name, and not from the terminal', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: createTestNode(), enrolled: false })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    const steps = within(await screen.findByText('Waiting for you to approve this device').then((heading) => heading.closest('.signers-card') as HTMLElement))
    expect(steps.getByText(/Approve it from one of your devices: Browser\. In Settings, open “Browsers and apps that sign”/)).toBeInTheDocument()
    expect(steps.getByText(/The terminal cannot add a second device unless the command line is already one of your devices/)).toBeInTheDocument()
    expect(steps.queryByText('/usr/local/bin/agency --dir /var/agency device-add')).not.toBeInTheDocument()
  })

  it('falls back to the plain command and the install guide when the node does not give its own', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: createMockNode({ deviceCommand: false }), enrolled: false })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText('agency device-add')).toBeInTheDocument()
    expect(screen.getByText(/the install guide \(docs\/install\.md\)/)).toBeInTheDocument()
  })

  it('names the orgs when one has a device to approve from and another has none yet', async () => {
    const user = userEvent.setup()
    const node = createMockNode({ moreOrgs: true })
    const mixed = async (request: Request): Promise<Response> => {
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/devices' || request.method !== 'GET') return node.handle(request)
      const real = (await (await node.handle(request)).json()) as { orgs: unknown[]; requests: unknown[] }
      const lab = { org: 'lab', devices: [] }
      const acme = { org: 'acme', devices: [{ id: 'd-aaaaaaaaaaaa', label: 'Laptop', publicKey: 'A'.repeat(43) + '=', addedAt: '2026-11-24T12:00:00Z' }] }
      return new Response(JSON.stringify({ ...real, orgs: [acme, lab] }), { status: 200, headers: { 'content-type': 'application/json' } })
    }
    renderApp({ path: '/devices', node, enrolled: false, client: createApiClient(mixed) })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    expect(await screen.findByText(/^In Acme: Approve it from one of your devices: Laptop\./)).toBeInTheDocument()
    expect(screen.getByText(/^In Lab: On the machine running your home node/)).toBeInTheDocument()
  })

  it('shows the code large while it waits, and says it is approved once it is', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, enrolled: false, keyStore, client: slowDeviceListAfterRequest(node) })
    await user.click(await screen.findByRole('button', { name: 'Request registration' }))
    // The code is behind the ⓘ before the click as well, and stands in the card only once the node lists the request
    // as waiting: wait for that, or the code found is the one of a moment ago.
    await screen.findByText(/Waiting for you to approve this device/)
    const code = await screen.findByLabelText('Pairing code of this device')
    expect(code.closest('[data-slot="info-content"]')).toBeNull()
    node.addDeviceFromTerminal((await browserKey(keyStore)).pairingCode)
    expect(await screen.findByText('this device', undefined, { timeout: 8000 })).toBeInTheDocument()
    expect(screen.queryByText('Waiting for you to approve this device')).not.toBeInTheDocument()
  })

  it('reads in Japanese', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: createMockNode(), enrolled: false, locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: '登録をリクエスト' }))
    expect(await screen.findByText('承認を待っています')).toBeInTheDocument()
    expect(screen.getByText('/usr/local/bin/agency --dir /var/agency device-add')).toBeInTheDocument()
  })
})

describe('a device list that stays current while the screen is open', () => {
  afterEach(() => focusManager.setFocused(undefined))

  it('shows a request that arrives after the screen has loaded, with its button, without a reload', async () => {
    const node = createTestNode()
    // The poll is made fast, so that the test waits for its own, not for a 4-second one.
    renderApp({ path: '/devices', node, enrolled: true, devicesPollMs: 50 })
    expect(await screen.findByText('this device')).toBeInTheDocument()
    const other = await otherDeviceAsks(node, 'Phone')
    // Within less than the real poll (4 seconds): it is the injected one that is waited for.
    expect(await screen.findByLabelText('Pairing code of Phone', undefined, { timeout: 3000 })).toHaveTextContent(other.pairingCode)
    expect(await screen.findByRole('button', { name: 'The codes match: approve it' })).toBeInTheDocument()
  })

  it('does not read the list while the tab is hidden, and reads it again when the tab is back', async () => {
    const node = createTestNode()
    let reads = 0
    const counted = createApiClient(async (request) => {
      // A read takes a moment, as it does on a busy machine, so that one is on its way when the tab is hidden.
      await new Promise((resolve) => setTimeout(resolve, 30))
      if (request.method === 'GET' && new URL(request.url, 'http://mock.local').pathname === '/api/devices') reads += 1
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, enrolled: true, client: counted, devicesPollMs: 50 })
    expect(await screen.findByText('this device')).toBeInTheDocument()
    focusManager.setFocused(false)
    // A read that began before the tab was hidden is counted when it reaches the node: what is counted is taken once none is on its way, and then no poll may add one.
    await waitFor(() => expect(currentQueryClient().isFetching({ queryKey: DEVICES_KEY })).toBe(0))
    const whileHidden = reads
    // Twenty polls would have come in this time.
    await new Promise((resolve) => setTimeout(resolve, 1000))
    // Not one poll: a region that mounts or is read once in this time makes one read, and it is not what is tested.
    expect(reads - whileHidden).toBeLessThanOrEqual(1)
    const other = await otherDeviceAsks(node, 'Tablet')
    focusManager.setFocused(true)
    expect(await screen.findByLabelText('Pairing code of Tablet')).toHaveTextContent(other.pairingCode)
  })

  it('takes the notice on the other screens away by itself once the device is approved', async () => {
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/org', node, enrolled: false, keyStore, devicesPollMs: 50 })
    const key = await browserKey(keyStore)
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: key.publicKey })
    expect(await screen.findByText('This device is waiting to be added. Open it to see the code to confirm.')).toBeInTheDocument()
    node.addDeviceFromTerminal(key.pairingCode)
    await waitFor(() => expect(screen.queryByText('This device is waiting to be added. Open it to see the code to confirm.')).not.toBeInTheDocument())
  })

  describe('how often the real app reads it', () => {
    /** The shortest interval any part of the page asks the device list to be read at. */
    const shortestPoll = (): number | false => {
      const query = currentQueryClient().getQueryCache().find({ queryKey: DEVICES_KEY })
      const intervals = (query?.observers ?? []).map((observer) => {
        const interval = observer.options.refetchInterval
        return typeof interval === 'function' ? interval(query as never) : interval
      })
      return Math.min(...intervals.filter((one): one is number => typeof one === 'number'))
    }

    /**
     * Waits until the page has put its readers on the list, then until they ask for `ms`. It looks only at how the queries are set, so it waits for
     * nothing the node answers and for no real time: a poll that took a while to come would not move it.
     */
    const pollsEvery = (ms: number): Promise<void> => waitFor(() => expect(shortestPoll()).toBe(ms))

    it('reads it every 4 seconds while the devices screen is open', async () => {
      renderApp({ path: '/devices', node: createTestNode(), enrolled: true })
      await pollsEvery(DEVICES_LIVE_MS)
      expect(DEVICES_LIVE_MS).toBe(4_000)
    })

    it('reads it every 4 seconds on the other screens only while this device is not added, and every 30 seconds once it is', async () => {
      renderApp({ path: '/org', node: createMockNode(), enrolled: false })
      await screen.findByText('This device is not added yet. To decide or comment, it has to be added.')
      await pollsEvery(DEVICES_LIVE_MS)
    })

    it('reads it every 30 seconds on the other screens once this device is added', async () => {
      renderApp({ path: '/org', node: createTestNode(), enrolled: true })
      // The notice's reader asks for 30 seconds until the list is read, so the wait is for the list: after it, a device that is added stays at 30.
      await waitFor(() => expect(currentQueryClient().getQueryData(DEVICES_KEY)).toBeDefined())
      await pollsEvery(POLL_MS)
    })
  })
})

describe('the prompt to add this device', () => {
  it('leads from the first screen to adding it, in one sentence that says why', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', enrolled: false })
    const notice = (await screen.findByText('This device is not added yet. To decide or comment, it has to be added.')).closest('.device-notice')
    expect(notice).not.toBeNull()
    const [fromNotice] = screen.getAllByRole('link', { name: 'Add this device' })
    await user.click(fromNotice as HTMLElement)
    expect(await screen.findByRole('heading', { level: 2, name: 'Browsers and apps that sign' })).toBeInTheDocument()
    expect(screen.queryByText('This device is not added yet. To decide or comment, it has to be added.', { selector: '.device-notice p' })).not.toBeInTheDocument()
  })

  it('says the device is waiting once it asked, and points to its code', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const held = await browserKey(keyStore)
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: held.publicKey })
    renderApp({ path: '/desk', node, keyStore })
    expect(await screen.findByText('This device is waiting to be added. Open it to see the code to confirm.')).toBeInTheDocument()
    await user.click(screen.getByRole('link', { name: 'See the code' }))
    expect(await screen.findByLabelText('Pairing code of this device')).toHaveTextContent(held.pairingCode)
  })

  it('is gone once the device is added', async () => {
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const held = await browserKey(keyStore)
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: held.publicKey })
    node.addDeviceFromTerminal(held.pairingCode)
    renderApp({ path: '/desk', node, keyStore })
    await screen.findByRole('option', { name: /Add a second frontend agent/ })
    expect(document.querySelector('.device-notice')).toBeNull()
  })
})

describe('an empty desk', () => {
  it('says nothing waits, shows no blank paper to pick from, and has no one waiting on the viewer', async () => {
    renderApp({ path: '/desk', nothingWaiting: true, earlierDecisions: false })
    expect(await screen.findByText('No request needs your reply.')).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Inbox')
    expect(screen.queryByRole('article')).not.toBeInTheDocument()
    expect(screen.queryByText(/Pick a document/)).not.toBeInTheDocument()
  })
})

describe('whether this browser keeps its key', () => {
  const storage = (value: unknown): void => void Object.defineProperty(navigator, 'storage', { value, configurable: true })
  afterEach(() => Reflect.deleteProperty(navigator, 'storage'))

  it('explains how to register again after clearing this browser’s site data', async () => {
    storage({ persisted: () => Promise.resolve(true), persist: () => Promise.resolve(true) })
    renderApp({ path: '/devices', enrolled: true })
    expect(await screen.findByText('Clearing the site data also removes the key. Then register this browser again.')).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByText(/when it runs short of space/)).not.toBeInTheDocument())
  })

  it('says the browser may remove it, and that this browser would have to be added again, when it has not promised or cannot say', async () => {
    storage({ persisted: () => Promise.resolve(false), persist: () => Promise.resolve(false) })
    const first = renderApp({ path: '/devices', enrolled: true })
    expect(await screen.findByText('Clearing the site data also removes the key. Then register this browser again.')).toBeInTheDocument()
    expect(screen.getByText(/when it runs short of space.*The key cannot be copied/)).toBeInTheDocument()
    first.unmount()
    storage(undefined)
    renderApp({ path: '/devices', enrolled: true })
    expect(await screen.findByText(/when it runs short of space.*The key cannot be copied/)).toBeInTheDocument()
  })

  it('asks the browser to keep the key when the person asks to add this device, not before', async () => {
    const persist = vi.fn(() => Promise.resolve(true))
    storage({ persisted: () => Promise.resolve(false), persist })
    const user = userEvent.setup()
    const node = createMockNode()
    let take = (): void => undefined
    const isTaken = new Promise<void>((resolve) => { take = resolve })
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/devices/requests') await isTaken
      return node.handle(request)
    })
    renderApp({ path: '/devices', node, client, enrolled: false, keyStore: memoryKeyStore() })
    const ask = await screen.findByRole('button', { name: 'Request registration' })
    expect(persist).not.toHaveBeenCalled()
    await user.click(ask)
    await waitFor(() => expect(persist).toHaveBeenCalledTimes(1))
    const kept = /keeps this device’s key until you clear its site data/
    expect(await screen.findByText(kept)).toBeInTheDocument()
    // The part is drawn anew once the node has taken the request, and says the same of the key.
    take()
    expect(await screen.findByText('Waiting for you to approve this device')).toBeInTheDocument()
    expect(screen.getByText(kept)).toBeInTheDocument()
  })

  it('does not say a key is lost on a first visit, nor when the key is found again on the next one', async () => {
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    const first = renderApp({ path: '/devices', node, enrolled: false, keyStore })
    await screen.findByRole('button', { name: 'Request registration' })
    expect(screen.queryByText(/earlier key is gone/)).not.toBeInTheDocument()
    first.unmount()
    // The same key is held now: it is found, not made, and the note of the first visit is there. (Another store object
    // over it, as a reload makes one: a store is read once, so the first would answer from memory.)
    renderApp({ path: '/devices', node, enrolled: false, keyStore: { load: keyStore.load, save: keyStore.save } })
    await screen.findByRole('button', { name: 'Request registration' })
    expect(screen.queryByText(/earlier key is gone/)).not.toBeInTheDocument()
    expect(window.localStorage.getItem('agency.deviceKeyLost')).toBeNull()
  })

  it('says an earlier key is gone, in both languages, when a new one had to be made after one was noted', async () => {
    window.localStorage.setItem('agency.deviceKeyMade', 'yes')
    const first = renderApp({ path: '/devices', node: createMockNode(), enrolled: false, keyStore: memoryKeyStore() })
    const alert = await screen.findByRole('alert', { name: '' })
    expect(alert).toHaveTextContent('earlier key is gone')
    expect(alert.closest('.signers-head')?.querySelectorAll('[data-slot="info"]')).toHaveLength(1)
    first.unmount()
    renderApp({ path: '/devices', node: createMockNode(), enrolled: false, keyStore: memoryKeyStore(), locale: 'ja' })
    expect(await screen.findByRole('alert')).toHaveTextContent('このブラウザの鍵が消えました。')
  })

  it('stops saying it once the new key is added, and does not say it again after a reload', async () => {
    window.localStorage.setItem('agency.deviceKeyMade', 'yes')
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, enrolled: false, keyStore })
    expect(await screen.findByText(/The site data may have been cleared/)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Request registration' }))
    await screen.findByText(/Waiting for you to approve this device/)
    expect(screen.getByRole('alert')).toHaveTextContent('earlier key is gone')
    expect(node.addDeviceFromTerminal((await browserKey(keyStore)).pairingCode)).toBe(true)
    await refreshQueries()
    await screen.findByText('this device')
    await waitFor(() => expect(screen.queryByText(/earlier key is gone/)).not.toBeInTheDocument())
    expect(window.localStorage.getItem('agency.deviceKeyLost')).toBeNull()
  })

  it('says the key could not be read, and neither makes another nor says the earlier one is gone, when reading it fails', async () => {
    window.localStorage.setItem('agency.deviceKeyMade', 'yes')
    let saves = 0
    const keyStore = {
      load: () => Promise.reject(new Error('The database is blocked.')),
      save: () => {
        saves += 1
        return Promise.resolve()
      },
    }
    renderApp({ path: '/devices', node: createMockNode(), enrolled: false, keyStore })
    expect(await screen.findByRole('alert')).toHaveTextContent('The database is blocked.')
    expect(screen.queryByText(/earlier key is gone/)).not.toBeInTheDocument()
    expect(saves).toBe(0)
    expect(window.localStorage.getItem('agency.deviceKeyLost')).toBeNull()
  })
})
