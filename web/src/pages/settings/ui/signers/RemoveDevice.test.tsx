import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode, TEST_DEVICE_ID, testKeyStore } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { deviceIdOf } from '@/shared/public-key'

const other = await deviceKeyOf(await generateKeyPair())
const tablet = await deviceKeyOf(await generateKeyPair())
const OTHER_ID = deviceIdOf(other.pairingCode)
const withLaptop = (options: Parameters<typeof createTestNode>[0] = {}) =>
  createTestNode({ ...options, devices: [{ id: OTHER_ID, label: 'Work laptop', publicKey: other.publicKey }] })

const listedBy = async (node: ReturnType<typeof createTestNode>): Promise<Array<[string, string[]]>> =>
  (await createApiClient((request) => node.handle(request)).devices()).orgs.map((one) => [one.org, one.devices.map((device) => device.label)])

/**
 * Confirms the removal. The button is there, but disabled, until the account and the pairing code it names have been read (a click on it
 * does nothing), so the click waits until it is enabled instead of racing those two reads.
 */
const confirmRemoval = async (user: ReturnType<typeof userEvent.setup>, scope: Pick<typeof screen, 'findByRole'> = screen): Promise<void> => {
  const button = await scope.findByRole('button', { name: 'Remove' })
  await waitFor(() => expect(button).toBeEnabled())
  await user.click(button)
}

describe('removing one of the account’s devices', () => {
  it('asks first, naming the device by its label and its pairing code, and says it can never sign again', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(await within(panel).findByText(`Work laptop (pairing code ${other.pairingCode}) can never sign again.`)).toBeInTheDocument()
    expect(within(panel).queryByText(/This is the device you are using/)).not.toBeInTheDocument()
    // Nothing is removed until it is confirmed.
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it('removes it when confirmed, as this browser signs it, and the device leaves the list when the node stops listing it', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    const before = (await screen.findByLabelText('Pairing code of this device')).textContent
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    await confirmRemoval(user)
    expect(await screen.findByText('Work laptop is removed. It can never sign again.')).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser']]])
    // Another device's removal leaves this browser's own key alone.
    expect(screen.getByLabelText('Pairing code of this device').textContent).toBe(before)
    expect(screen.queryByRole('button', { name: 'Request registration' })).not.toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Remove Work laptop' })).not.toBeInTheDocument())
  })

  it('does nothing when the person cancels', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    await user.click(await screen.findByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('alertdialog', { name: 'Remove Work laptop?' })).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it('removes a device from every org that lists it with one confirmation, and says so before', async () => {
    const user = userEvent.setup()
    const node = withLaptop({ deviceOrgs: ['acme', 'club'] })
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    const orgs = (await listedBy(node)).map(([org]) => org)
    expect(orgs).toEqual(['acme', 'club'])
    expect(within(panel).getByText('It is removed from Acme, club.')).toBeInTheDocument()
    await confirmRemoval(user, within(panel))
    await screen.findByText('Work laptop is removed. It can never sign again.')
    expect((await listedBy(node)).every(([, labels]) => !labels.includes('Work laptop'))).toBe(true)
  })

  it('says separately what removing this very device means: this browser can no longer sign', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Browser?' })
    expect(within(panel).getByText(/This is the device you are using\. After it is removed, this browser can no longer sign with this key, and the key cannot be added again\. The browser then makes a new key, which has to be added as a new device\./)).toBeInTheDocument()
  })

  it('says the device is removed and only the new key failed, in the browser’s words, when the browser cannot keep a new key', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    const failing = { load: testKeyStore().load, save: () => Promise.reject(new Error('The key store is full.')) }
    renderApp({ path: '/devices', node, enrolled: true, keyStore: failing })
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    await confirmRemoval(user)
    expect(await screen.findByText('The device is removed, but this browser could not make a new key: The key store is full.')).toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Work laptop']]])
  })

  it('makes a new key when this browser removes itself, and offers to add that one, never the revoked key', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    const kept = vi.fn(() => Promise.resolve())
    renderApp({ path: '/devices', node, enrolled: true, keyStore: { load: testKeyStore().load, save: kept } })
    const before = (await screen.findByLabelText('Pairing code of this device')).textContent
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    await confirmRemoval(user)
    expect(await screen.findByText(/This device is removed\. This browser made a new key, which is not added yet/)).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Work laptop']]])
    expect(await screen.findByRole('button', { name: 'Request registration' })).toBeInTheDocument()
    expect((await screen.findByLabelText('Pairing code of this device')).textContent).not.toBe(before)
    // The new key is kept in the browser's store, so that it is the one the next visit finds.
    expect(kept).toHaveBeenCalledTimes(1)
  })

  it('keeps its key while the removal of this browser is only held for the root key’s node', async () => {
    const user = userEvent.setup()
    const node = withLaptop({ pendingRoot: true })
    renderApp({ path: '/devices', node, enrolled: true })
    const before = (await screen.findByLabelText('Pairing code of this device')).textContent
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    await confirmRemoval(user)
    await screen.findByText(/The removal waits for the root key’s node to sign it/)
    expect(screen.getByText('agency root-sign', { selector: '.signers-note code' })).toBeInTheDocument()
    expect(screen.getByLabelText('Pairing code of this device').textContent).toBe(before)
    expect(screen.queryByRole('button', { name: 'Request registration' })).not.toBeInTheDocument()
  })

  it('does not offer to remove the only device of the account, and says why', async () => {
    renderApp({ path: '/devices' })
    expect(await screen.findByText(/Browser is your only device in Acme, so it cannot be removed here: no device there could sign after it\./)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Remove Browser' })).not.toBeInTheDocument()
    expect(screen.getByText(/agency device-add adds one/)).toBeInTheDocument()
  })

  it('says a removal the root key’s node holds is sent, not done, and leaves the device listed', async () => {
    const user = userEvent.setup()
    const node = withLaptop({ pendingRoot: true })
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    await confirmRemoval(user)
    expect(await screen.findByText(/To complete the removal, run this command on the node that holds the root key\./)).toBeInTheDocument()
    expect(screen.queryByText('Work laptop is removed. It can never sign again.')).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  describe('when the node hands the removal to the root key’s node (delivered)', () => {
    const CHANGES = '/api/devices/changes'
    const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
    const delivered = () => new Response(JSON.stringify({ outcome: 'delivered' }), { status: 200, headers: { 'content-type': 'application/json' } })
    /** A node that answers `delivered`: `isCaughtUp` applies the change at once, as a node that has already caught up lists it; `failsAfter` refuses the list read after the change. */
    const handingOn = (node: ReturnType<typeof createTestNode>, { isCaughtUp = false, failsAfter = false, answer = delivered } = {}) => {
      let isSent = false
      return createApiClient(async (request) => {
        if (pathOf(request) === CHANGES) {
          isSent = true
          if (isCaughtUp) await node.handle(request)
          return answer()
        }
        if (failsAfter && isSent && pathOf(request) === '/api/devices') return new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } })
        return node.handle(request)
      })
    }

    it('says it was handed on, not that the device is removed, while this node still lists it', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: handingOn(node), enrolled: true })
      await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
      await confirmRemoval(user)
      expect(await screen.findByText('It will leave the list when this home node receives the result.')).toBeInTheDocument()
      expect(screen.queryByText('Work laptop is removed. It can never sign again.')).not.toBeInTheDocument()
    })

    it('says the device is removed when the list read again no longer has it', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: handingOn(node, { isCaughtUp: true }), enrolled: true })
      await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
      await confirmRemoval(user)
      expect(await screen.findByText('Work laptop is removed. It can never sign again.')).toBeInTheDocument()
      expect(screen.queryByText(/It will leave the list when this home node receives the result/)).not.toBeInTheDocument()
    })

    it('says it was handed on when the list cannot be read again', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: handingOn(node, { isCaughtUp: true, failsAfter: true }), enrolled: true })
      await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
      await confirmRemoval(user)
      expect(await screen.findByText('It will leave the list when this home node receives the result.')).toBeInTheDocument()
      expect(screen.queryByText('Work laptop is removed. It can never sign again.')).not.toBeInTheDocument()
    })

    describe('when the answer is not a delivery', () => {
      const answering = (body: string) => () => new Response(body, { status: 200, headers: { 'content-type': 'application/json' } })
      it('says the device is removed for an answer that is null, once the list read again no longer has it', async () => {
        const user = userEvent.setup()
        const node = withLaptop()
        renderApp({ path: '/devices', node, client: handingOn(node, { isCaughtUp: true, answer: answering('null') }), enrolled: true })
        await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
        await confirmRemoval(user)
        expect(await screen.findByText('Work laptop is removed. It can never sign again.')).toBeInTheDocument()
      })

      it.each([
        ['an applied removal', JSON.stringify({ outcome: 'applied' })],
        ['an answer with no outcome', JSON.stringify({})],
        ['an answer that is null', 'null'],
      ])('says it is not known whether it took effect for %s, and not that it was handed on', async (_name, body) => {
        const user = userEvent.setup()
        const node = withLaptop()
        renderApp({ path: '/devices', node, client: handingOn(node, { isCaughtUp: true, failsAfter: true, answer: answering(body) }), enrolled: true })
        await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
        await confirmRemoval(user)
        expect(await screen.findByText(/The home node did not answer/)).toBeInTheDocument()
        expect(screen.queryByText(/It will leave the list when this home node receives the result/)).not.toBeInTheDocument()
      })
    })

    it('says it was handed on for an applied removal the list read again still has', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      const applied = createApiClient(async (request) => (pathOf(request) === CHANGES ? new Response(JSON.stringify({ outcome: 'applied' }), { status: 200, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
      renderApp({ path: '/devices', node, client: applied, enrolled: true })
      await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
      await confirmRemoval(user)
      expect(await screen.findByText('It will leave the list when this home node receives the result.')).toBeInTheDocument()
      expect(screen.queryByText('Work laptop is removed. It can never sign again.')).not.toBeInTheDocument()
    })

    it('keeps this browser’s key while its own removal is handed on and still listed', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: handingOn(node), enrolled: true })
      const before = (await screen.findByLabelText('Pairing code of this device')).textContent
      await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
      await confirmRemoval(user)
      await screen.findByText(/It will leave the list when this home node receives the result/)
      expect(screen.getByLabelText('Pairing code of this device').textContent).toBe(before)
      expect(screen.queryByText(/This device is removed/)).not.toBeInTheDocument()
    })
  })

  it('says the node’s refusal, and the device stays', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    const refusing = createApiClient(async (request) =>
      new URL(request.url, 'http://mock.local').pathname === '/api/devices/changes'
        ? new Response(JSON.stringify({ error: 'The root refused it.' }), { status: 409, headers: { 'content-type': 'application/json' } })
        : node.handle(request),
    )
    renderApp({ path: '/devices', node, client: refusing, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    await confirmRemoval(user)
    const dialog = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Could not remove the device. The node did not accept it: “The root refused it.”')
    // It is not said any more once the question was left and is asked again, and the focus is back where it was asked from.
    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    expect(screen.getByRole('button', { name: 'Remove Work laptop' })).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'Remove Work laptop' }))
    expect(within(await screen.findByRole('alertdialog')).queryByRole('alert')).not.toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it.each([
    ['the device', 'Remove Work laptop'],
    ['the only other device', 'Remove Browser'],
  ])('still says why the node refused it when the list read again no longer has %s', async (_gone, button) => {
    const user = userEvent.setup()
    const node = withLaptop()
    let isGone = false
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path === '/api/devices/changes') {
        isGone = true
        return new Response(JSON.stringify({ error: 'The root refused it.' }), { status: 409, headers: { 'content-type': 'application/json' } })
      }
      const reply = await node.handle(request)
      if (!isGone || path !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ devices: Array<{ id: string }> }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => one.id !== OTHER_ID) })) }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: button }))
    await confirmRemoval(user)
    await waitFor(() => expect(screen.queryByRole('button', { name: button, hidden: true })).not.toBeInTheDocument())
    expect(screen.getByText('Could not remove the device. The node did not accept it: “The root refused it.”')).toBeInTheDocument()
  })

  it('reads the devices again before it signs, so that the rule of the last device is the node’s now, not a few seconds ago', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    let isReduced = false
    let changes = 0
    // After the person has been asked, the other device goes: the list the node gives is now one device.
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path === '/api/devices/changes') changes += 1
      const reply = await node.handle(request)
      if (!isReduced || path !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ devices: Array<{ id: string }> }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => one.id !== OTHER_ID) })) }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Browser?' })
    isReduced = true
    await confirmRemoval(user, within(panel))
    expect(await screen.findByText(/^Could not remove the device\. Browser is your only device in Acme/)).toBeInTheDocument()
    expect(changes).toBe(0)
    expect(await listedBy(node)).toEqual([['acme', ['Browser', 'Work laptop']]])
  })

  it('signs the removal for the orgs the node lists now, not those it listed when the person was asked', async () => {
    const user = userEvent.setup()
    const node = withLaptop({ deviceOrgs: ['acme', 'club'] })
    let isFull = false
    // When the person is asked the list has one org; by the time they confirm, the node lists the device in two.
    const client = createApiClient(async (request) => {
      const reply = await node.handle(request)
      if (isFull || new URL(request.url, 'http://mock.local').pathname !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ org: string }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.filter((one) => one.org === 'acme') }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    isFull = true
    await confirmRemoval(user, within(panel))
    await screen.findByText('Work laptop is removed. It can never sign again.')
    expect((await listedBy(node)).every(([, labels]) => !labels.includes('Work laptop'))).toBe(true)
  })

  describe('while decisions are kept in this browser for sending', () => {
    const kept = (signer: string) => ({
      id: 'e-1', org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Add a second frontend agent', text: '', draft: { text: '', choice: null },
      envelope: { body: { id: 'e-1', account: 'alice' }, signer, signature: 'c2ln' }, createdAt: '2026-11-27T10:00:00Z', attempts: 1, phase: 'failed', reason: 'The node is busy.',
    })
    afterEach(() => window.localStorage.removeItem('agency.outbox'))

    it('does not offer to remove this device, whose key signed them, and says to send or discard them first', async () => {
      window.localStorage.setItem('agency.outbox', JSON.stringify([kept(TEST_DEVICE_ID)]))
      renderApp({ path: '/devices', node: withLaptop(), enrolled: true })
      expect(await screen.findByText('1 decision has not been sent yet, and removing this device would stop it for good. Send or discard it under “Handled” in the inbox first.')).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: 'Remove Browser' })).not.toBeInTheDocument()
      // Another device's removal is not touched by them.
      expect(await screen.findByRole('button', { name: 'Remove Work laptop' })).toBeInTheDocument()
    })

    it('offers it when what is kept was signed by another device', async () => {
      window.localStorage.setItem('agency.outbox', JSON.stringify([kept(OTHER_ID)]))
      renderApp({ path: '/devices', node: withLaptop(), enrolled: true })
      expect(await screen.findByRole('button', { name: 'Remove Browser' })).toBeInTheDocument()
    })
  })

  it('says in the confirmation how many decisions the node holds as saved, not delivered, and that those the device signed will be refused', async () => {
    const user = userEvent.setup()
    // The sample log has one decision the node holds for a team that is asleep.
    renderApp({ path: '/devices', node: withLaptop(), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(await within(panel).findByText('1 decision is saved, not delivered. Any that Work laptop signed will be refused once it is removed.')).toBeInTheDocument()
  })

  it('says it of the ones made in this browser when it is this device that goes, and still lets it go', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Browser' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Browser?' })
    expect(await within(panel).findByText('1 decision is saved, not delivered. The ones made in this browser will be refused once it is removed.')).toBeInTheDocument()
    await confirmRemoval(user, within(panel))
    expect(await screen.findByText(/This device is removed\./)).toBeInTheDocument()
    expect(await listedBy(node)).toEqual([['acme', ['Work laptop']]])
  })

  it('asks the node for as many entries of the log as it gives, and says "at least" when the answer is full', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    const asked: string[] = []
    // A log that is full (200 entries), each one held by the node: the count read is a floor, not the number there are.
    const client = createApiClient(async (request) => {
      const url = new URL(request.url, 'http://mock.local')
      const reply = await node.handle(request)
      if (url.pathname !== '/api/decisions' || request.method !== 'GET') return reply
      asked.push(url.search)
      const log = (await reply.json()) as { entries: Array<{ id: string; state: { kind: string } }> }
      const [first] = log.entries
      const many = Array.from({ length: 200 }, (_, index) => ({ ...first, id: `e-${index}`, state: { kind: 'queued', attempts: 1, nextAt: '2026-11-24T12:05:00Z' } }))
      return new Response(JSON.stringify({ entries: many }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(await within(panel).findByText('At least 200 decisions are saved, not delivered. Any that Work laptop signed will be refused once it is removed.')).toBeInTheDocument()
    expect(asked.some((search) => search.includes('limit=200'))).toBe(true)
  })

  describe('when the node records which device signed each undelivered decision', () => {
    type Held = { org?: string; signer?: string; state?: { kind: string; attempts?: number } }
    // The sample log's one entry, made over into the given entries (each one held by the node unless it says otherwise).
    const clientWith = (node: ReturnType<typeof createTestNode>, held: readonly Held[]) =>
      createApiClient(async (request) => {
        const reply = await node.handle(request)
        if (new URL(request.url, 'http://mock.local').pathname !== '/api/decisions' || request.method !== 'GET') return reply
        const log = (await reply.json()) as { entries: Array<Record<string, unknown>> }
        const [first] = log.entries
        const { signer: _none, ...sample } = first ?? {}
        const entries = held.map((one, index) => ({ ...sample, id: `e-${index}`, ...(one.org === undefined ? {} : { org: one.org }), ...(one.signer === undefined ? {} : { signer: one.signer }), state: one.state ?? { kind: 'queued', attempts: 1, nextAt: '2026-11-24T12:05:00Z' } }))
        return new Response(JSON.stringify({ entries }), { headers: { 'content-type': 'application/json' } })
      })
    const open = async (held: readonly Held[], name: 'Remove Work laptop' | 'Remove Browser') => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: clientWith(node, held), enrolled: true })
      await user.click(await screen.findByRole('button', { name }))
      const panel = await screen.findByRole('alertdialog', { name: `${name}?` })
      await within(panel).findByText(/can never sign again\./)
      return panel
    }

    it('counts only the ones the device signed, and says how many have no signer recorded', async () => {
      const panel = await open([{ signer: OTHER_ID }, { signer: OTHER_ID }, { signer: TEST_DEVICE_ID }, {}], 'Remove Work laptop')
      expect(await within(panel).findByText('2 decisions saved, not delivered were signed by Work laptop. The node will refuse them once Work laptop is removed.')).toBeInTheDocument()
      expect(within(panel).getByText('For 1 of the decisions saved, not delivered, the signer is not recorded. Any that Work laptop signed will be refused once it is removed.')).toBeInTheDocument()
    })

    it('says "was" and "it" of one', async () => {
      const panel = await open([{ signer: OTHER_ID }, { signer: TEST_DEVICE_ID }], 'Remove Work laptop')
      expect(await within(panel).findByText('1 decision saved, not delivered was signed by Work laptop. The node will refuse it once Work laptop is removed.')).toBeInTheDocument()
      expect(within(panel).queryByText(/signer is not recorded/)).not.toBeInTheDocument()
    })

    it('says of this browser that they were signed in it', async () => {
      const panel = await open([{ signer: TEST_DEVICE_ID }, { signer: OTHER_ID }, {}], 'Remove Browser')
      expect(await within(panel).findByText('1 decision saved, not delivered was signed in this browser. The node will refuse it once this device is removed.')).toBeInTheDocument()
      expect(within(panel).getByText('For 1 of the decisions saved, not delivered, the signer is not recorded. Any made in this browser will be refused once it is removed.')).toBeInTheDocument()
    })

    it('says nothing of the ones another device signed when every signer is recorded', async () => {
      const panel = await open([{ signer: TEST_DEVICE_ID }, { signer: TEST_DEVICE_ID }], 'Remove Work laptop')
      expect(within(panel).queryByText(/saved, not delivered/)).not.toBeInTheDocument()
    })

    it('says only that the signer is not recorded when the others are recorded and this device signed none', async () => {
      const panel = await open([{ signer: TEST_DEVICE_ID }, {}, {}], 'Remove Work laptop')
      expect(await within(panel).findByText('For 2 of the decisions saved, not delivered, the signer is not recorded. Any that Work laptop signed will be refused once it is removed.')).toBeInTheDocument()
      expect(within(panel).queryByText(/were signed by|was signed by/)).not.toBeInTheDocument()
    })

    it('does not count a decision of an org the device is not listed in, even under the same id', async () => {
      const panel = await open([{ signer: OTHER_ID, org: 'club' }], 'Remove Work laptop')
      expect(within(panel).queryByText(/saved, not delivered/)).not.toBeInTheDocument()
    })

    it('does not count a decision that is no longer held by the node', async () => {
      const panel = await open([{ signer: OTHER_ID, state: { kind: 'delivered' } }, { signer: OTHER_ID }], 'Remove Work laptop')
      expect(await within(panel).findByText('1 decision saved, not delivered was signed by Work laptop. The node will refuse it once Work laptop is removed.')).toBeInTheDocument()
    })

    it('says "at least 1 decision", not "decisions", when one is counted in a full log', async () => {
      const others = Array.from({ length: 199 }, () => ({ signer: TEST_DEVICE_ID, state: { kind: 'applied' } }))
      const panel = await open([{ signer: OTHER_ID }, ...others], 'Remove Work laptop')
      expect(await within(panel).findByText('At least 1 decision saved, not delivered was signed by Work laptop. The node will refuse it once Work laptop is removed.')).toBeInTheDocument()
    })

    it('says it so of the total too, when no signer is recorded', async () => {
      const others = Array.from({ length: 199 }, () => ({ state: { kind: 'applied' } }))
      const panel = await open([{}, ...others], 'Remove Work laptop')
      expect(await within(panel).findByText('At least 1 decision is saved, not delivered. Any that Work laptop signed will be refused once it is removed.')).toBeInTheDocument()
    })

    it('says it in Japanese', async () => {
      const user = userEvent.setup()
      const node = withLaptop()
      renderApp({ path: '/devices', node, client: clientWith(node, [{ signer: OTHER_ID }, {}]), enrolled: true, locale: 'ja' })
      await user.click(await screen.findByRole('button', { name: 'Work laptopの登録を解除' }))
      const panel = await screen.findByRole('alertdialog', { name: 'Work laptopの登録を解除しますか？' })
      expect(await within(panel).findByText('ノードが預かっていて、まだチームに渡っていない決定のうち、Work laptopで署名した決定が 1 件あります。Work laptopの登録を解除すると、ノードはこれらを拒否します。')).toBeInTheDocument()
      expect(within(panel).getByText('ノードが預かっていて、まだチームに渡っていない決定のうち 1 件は、署名したブラウザやアプリが記録されていません。Work laptopで署名した決定は、登録を解除すると拒否されます。')).toBeInTheDocument()
    })

    it('says "at least" of the ones it counts when the log is full', async () => {
      const panel = await open(Array.from({ length: 200 }, () => ({ signer: OTHER_ID })), 'Remove Work laptop')
      expect(await within(panel).findByText('At least 200 decisions saved, not delivered were signed by Work laptop. The node will refuse them once Work laptop is removed.')).toBeInTheDocument()
    })
  })

  it('says nothing of undelivered decisions when the node holds none', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/devices', node: withLaptop({ earlierDecisions: false }), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    await within(panel).findByText(/can never sign again\./)
    expect(within(panel).queryByText(/saved, not delivered/)).not.toBeInTheDocument()
  })

  it('says where the device was removed and where it is still listed, and does not say it can never sign again of the latter', async () => {
    const user = userEvent.setup()
    // A second other device keeps the laptop from being the last one in club.
    const node = createTestNode({ deviceOrgs: ['acme', 'club'], devices: [{ id: OTHER_ID, label: 'Work laptop', publicKey: other.publicKey }, { id: deviceIdOf(tablet.pairingCode), label: 'Tablet', publicKey: tablet.publicKey }] })
    // This browser is added in acme only: in club it cannot sign the removal, so the laptop stays listed there.
    const client = createApiClient(async (request) => {
      const reply = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ org: string; devices: Array<{ id: string }> }> }
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => (org.org === 'club' ? { ...org, devices: org.devices.filter((one) => one.id !== TEST_DEVICE_ID) } : org)) }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Remove Work laptop' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Remove Work laptop?' })
    expect(within(panel).getByText('It is removed from Acme.')).toBeInTheDocument()
    expect(within(panel).getByText(/It is still listed in club/)).toBeInTheDocument()
    await confirmRemoval(user)
    expect(await screen.findByText('Work laptop is removed from Acme. It can never sign there again.')).toBeInTheDocument()
    expect(screen.queryByText('Work laptop is removed. It can never sign again.')).not.toBeInTheDocument()
    expect(await screen.findByText(/It is still listed in club/)).toBeInTheDocument()
  })

  it('says, with no button, that a device is listed only where this browser cannot sign, so it cannot be removed from here', async () => {
    const node = createTestNode({ deviceOrgs: ['acme', 'club'], devices: [{ id: OTHER_ID, label: 'Work laptop', publicKey: other.publicKey }, { id: deviceIdOf(tablet.pairingCode), label: 'Tablet', publicKey: tablet.publicKey }] })
    // This browser is added in acme, and the laptop is listed in club only.
    const client = createApiClient(async (request) => {
      const reply = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/devices' || request.method !== 'GET') return reply
      const list = (await reply.json()) as { orgs: Array<{ org: string; devices: Array<{ id: string }> }> }
      const kept = (org: string, id: string): boolean => (org === 'club' ? id !== TEST_DEVICE_ID : id !== OTHER_ID)
      return new Response(JSON.stringify({ ...list, orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.filter((one) => kept(org.org, one.id)) })) }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/devices', node, client, enrolled: true })
    expect(await screen.findByText('It is still listed in club: this device is not added there, so it cannot sign the removal.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Remove Work laptop' })).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    const user = userEvent.setup()
    const node = withLaptop()
    renderApp({ path: '/devices', node, enrolled: true, locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: 'Work laptopの登録を解除' }))
    const panel = await screen.findByRole('alertdialog', { name: 'Work laptopの登録を解除しますか？' })
    expect(await within(panel).findByText(`Work laptop(照合コード ${other.pairingCode})は、二度と署名できなくなります。`)).toBeInTheDocument()
    await user.click(within(panel).getByRole('button', { name: '登録を解除' }))
    expect(await screen.findByText('Work laptopの登録を解除しました。二度と署名できません。')).toBeInTheDocument()
  })
})
