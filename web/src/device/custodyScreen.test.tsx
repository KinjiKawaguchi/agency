import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import type { Custody } from '../api/clientApi'
import { createMockNode } from '../mock/node'
import { memoryKeyStore, refreshQueries, renderApp } from '../test/render'
import { TEST_DEVICE, TEST_DEVICE_ID, testKeyStore } from '../test/testDevice'
import { deviceKeyOf, generateKeyPair, type DeviceKey } from './deviceKey'

const handleOf = (node: ReturnType<typeof createMockNode>) => createApiClient((request) => node.handle(request))

/** A node whose account has this test's browser, with the custody it was added with (none: a device added before custody). */
const nodeWithBrowser = (custody?: Custody) =>
  createMockNode({ devices: [{ id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, ...(custody === undefined ? {} : { custody }) }] })

/** What another device does: asks the node to add it, saying where it keeps its key (or nothing). */
async function otherDeviceAsks(node: ReturnType<typeof createMockNode>, label: string, custody?: Custody): Promise<DeviceKey> {
  const key = await deviceKeyOf(await generateKeyPair())
  await handleOf(node).requestDevice({ label, publicKey: key.publicKey, ...(custody === undefined ? {} : { custody }) })
  return key
}

const requestCard = async (label: string) => within((await screen.findByLabelText(`Pairing code of ${label}`)).closest('li') as HTMLElement)

describe('a device that asks to be added says where it keeps its key', () => {
  it('says `browser` in the request of this browser, and says so on the screen before it asks and while it waits', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    const keyStore = memoryKeyStore()
    renderApp({ path: '/devices', node, enrolled: false, keyStore })
    expect(await screen.findByText(/This browser says its key is kept in “browser”/)).toBeInTheDocument()
    await user.click(await screen.findByRole('button', { name: 'Add this device' }))
    await screen.findByText(/Waiting for you to approve this device/)
    expect((await handleOf(node).devices()).requests).toMatchObject([{ custody: 'browser' }])
    expect(screen.getByText(/This browser says its key is kept in “browser”/)).toBeInTheDocument()
  })
})

describe('the approver sees what a request claims', () => {
  it('shows the custody as a claim Agency cannot check, next to the code, which is the check', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'hardware')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    const card = await requestCard('Phone')
    expect(card.getByText('This device says its key is kept in “hardware”. Agency cannot check this.')).toBeInTheDocument()
    expect(card.getByText(/The code is the check: approve a device only when you are looking at it/)).toBeInTheDocument()
  })

  it('says when a request says nothing, which counts as a file key', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Old CLI')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect((await requestCard('Old CLI')).getByText('This device does not say where its key is kept. It counts as a file key.')).toBeInTheDocument()
  })

  it('says it in Japanese, too', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'hardware')
    renderApp({ path: '/devices', node, keyStore: testKeyStore(), locale: 'ja' })
    expect(await screen.findByText('この端末は、鍵を「ハードウェア」に保管していると言っています。Agency にはこれを確かめられません。')).toBeInTheDocument()
    expect(screen.getByText(/確かめられるのはコードだけです/)).toBeInTheDocument()
  })

  it('does not approve a request that names a custody it has no word for: it says so, signs nothing and offers no button', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'browser')
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (request.method !== 'GET' || new URL(request.url).pathname !== '/api/devices') return answer
      const body = (await answer.json()) as { requests: Array<Record<string, unknown>> }
      return new Response(JSON.stringify({ ...body, requests: body.requests.map((one) => ({ ...one, custody: 'enclave' })) }), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, keyStore: testKeyStore() })
    expect((await requestCard('Phone')).getByText('This device named a place for its key that this screen has no word for, so it cannot be approved here.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'The codes match: approve it' })).toBeDisabled()
    expect((await handleOf(node).devices()).orgs[0]?.devices.map((one) => one.label)).toEqual(['Browser'])
  })
})

/** A client whose list of requests carries `via` as a newer node writes it. */
const clientWithVia = (node: ReturnType<typeof createMockNode>, via: unknown) =>
  createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (request.method !== 'GET' || new URL(request.url).pathname !== '/api/devices') return answer
    const body = (await answer.json()) as { requests: Array<Record<string, unknown>> }
    return new Response(JSON.stringify({ ...body, requests: body.requests.map((one) => ({ ...one, ...(via === undefined ? {} : { via }) })) }), { status: 200, headers: { 'content-type': 'application/json' } })
  })

describe('the approver sees how a request reached the node', () => {
  it.each([
    [{ kind: 'access', email: 'alice@acme.example' }, 'It reached the node through Access, signed in as alice@acme.example.'],
    [{ kind: 'oidc', subject: 'sub-1' }, 'It reached the node through the identity provider, as sub-1.'],
    [{ kind: 'local' }, 'It was sent straight to the node from its own machine, with no sign-in. A program running there can do that.'],
    [undefined, 'How it reached the node was not recorded.'],
  ])('says it, as the node wrote it, with the claim and next to the code: %j', async (via, sentence) => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'hardware')
    renderApp({ path: '/devices', node, client: clientWithVia(node, via), keyStore: testKeyStore() })
    const card = await requestCard('Phone')
    expect(card.getByText(sentence)).toBeInTheDocument()
    expect(card.getByText(/This device says its key is kept in “hardware”/)).toBeInTheDocument()
  })

  it('says nothing of it for a kind it has no word for, and still lets the request be read', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'browser')
    renderApp({ path: '/devices', node, client: clientWithVia(node, { kind: 'saml', subject: 'x' }), keyStore: testKeyStore() })
    const card = await requestCard('Phone')
    expect(card.queryByText(/reached the node|sent straight to the node|was not recorded/)).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'browser')
    renderApp({ path: '/devices', node, client: clientWithVia(node, { kind: 'local' }), keyStore: testKeyStore(), locale: 'ja' })
    expect(await screen.findByText('ノードのあるマシンから、サインインなしで直接届きました。そこで動くプログラムなら送れます。')).toBeInTheDocument()
  })
})

describe('approving a request signs the custody it claimed, and no more', () => {
  it('adds a browser’s claim as a browser, never as hardware, when a browser approves it, and lists it as such', async () => {
    const user = userEvent.setup()
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Tablet', 'browser')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect((await requestCard('Tablet')).queryByText(/waits for the root key’s node to sign it/)).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText('Tablet is added.')).toBeInTheDocument()
    expect((await handleOf(node).devices()).orgs[0]?.devices.find((one) => one.label === 'Tablet')?.custody).toBe('browser')
    await refreshQueries()
    expect(screen.getAllByText('key kept in “browser”')).toHaveLength(2)
  })

  it('adds a request that says nothing without a custody', async () => {
    const user = userEvent.setup()
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Old CLI')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    await requestCard('Old CLI')
    await user.click(screen.getByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText('Old CLI is added.')).toBeInTheDocument()
    expect((await handleOf(node).devices()).orgs[0]?.devices.find((one) => one.label === 'Old CLI')).not.toHaveProperty('custody')
  })
})

describe('a request this browser cannot add on its own waits for the root key’s node', () => {
  it('says before the click that a browser added before custody counts as a file key, and so holds a browser’s request', async () => {
    const node = nodeWithBrowser()
    await otherDeviceAsks(node, 'Tablet', 'browser')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect((await requestCard('Tablet')).getByText('Approving it here waits for the root key’s node to sign it: this device’s key counts as “file”, which ranks below “browser”.')).toBeInTheDocument()
  })

  it('says before the click that a browser cannot add hardware, and says what happened after it: held, and not added', async () => {
    const user = userEvent.setup()
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'hardware')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect((await requestCard('Phone')).getByText('Approving it here waits for the root key’s node to sign it: this device’s key counts as “browser”, which ranks below “hardware”.')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText(/Approved here; it takes effect once the root key’s node signs it/)).toBeInTheDocument()
    expect(screen.queryByText('Phone is added.')).not.toBeInTheDocument()
    expect((await handleOf(node).devices()).orgs[0]?.devices.map((one) => one.label)).toEqual(['Browser'])
  })

  it('says nothing of a hold for a request that claims a file key, which any device adds', async () => {
    const node = nodeWithBrowser()
    await otherDeviceAsks(node, 'Old CLI', 'file')
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect((await requestCard('Old CLI')).queryByText(/waits for the root key’s node/)).not.toBeInTheDocument()
  })

  it('says the hold in Japanese', async () => {
    const node = nodeWithBrowser('browser')
    await otherDeviceAsks(node, 'Phone', 'hardware')
    renderApp({ path: '/devices', node, keyStore: testKeyStore(), locale: 'ja' })
    expect(await screen.findByText('ここで承認すると、組織のルートキーのノードが署名するまで待ちます。この端末の鍵は「ブラウザ」として扱われ、「ハードウェア」より下の順位です。')).toBeInTheDocument()
  })
})
