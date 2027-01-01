import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { refreshQueries, renderApp } from '@/test/render'
import { TEST_DEVICE, TEST_DEVICE_ID, testKeyStore } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { orgNames } from './orgNames'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'

const OTHER_KEY = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='
const browser = (inOrgs: readonly string[]) => ({ id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, in: inOrgs })
const phone = (inOrgs: readonly string[]) => ({ id: 'd-phone', label: 'Phone', publicKey: OTHER_KEY, in: inOrgs })

/** An account of two orgs, Acme and Lab. */
const nodeWith = (devices: ReturnType<typeof browser>[]) => createMockNode({ moreOrgs: true, deviceOrgs: ['acme', 'lab'], devices })

it('keeps orgs with the same name distinct and uses the id for an unknown org', async () => {
  const node = nodeWith([])
  const viewer = await createApiClient((request) => node.handle(request)).me()
  const { names } = orgNames({ ...viewer, orgs: viewer.orgs.map((org) => ({ ...org, label: 'Workshop' })) })
  expect(names(['acme', 'lab', 'other'])).toBe('Workshop (acme), Workshop (lab), other')
})

describe('a browser that is a device of one org of the account', () => {
  it('lists the org that lacks its key, and asks for it with one request that the pairing code checks', async () => {
    const user = userEvent.setup()
    const node = nodeWith([browser(['acme']), phone(['lab'])])
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    expect(await screen.findByText('this device')).toBeInTheDocument()
    expect(await screen.findByText('This device is not yet registered in Lab')).toBeInTheDocument()
    expect(screen.getByText(/This device is not added in Lab\./)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Request registration in Lab' }))
    expect(await screen.findByText(/Waiting for you to approve this device in Lab/)).toBeInTheDocument()
    const { requests } = await createApiClient((request) => node.handle(request)).devices()
    expect(requests.map((one) => one.publicKey)).toEqual([TEST_DEVICE.publicKey])
    // The way to approve it is shown for the org that lacks it: a device it already has.
    expect(screen.getByText(/Approve it from one of your devices: Phone/)).toBeInTheDocument()
  })

  it('shows no ask once every org holds its key', async () => {
    renderApp({ path: '/devices', node: nodeWith([browser(['acme', 'lab'])]), keyStore: testKeyStore() })
    expect(await screen.findByText('this device')).toBeInTheDocument()
    expect(screen.queryByText('This device is not yet registered in Lab')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Request registration in Lab' })).not.toBeInTheDocument()
  })

  it('is told in Japanese which org lacks it', async () => {
    renderApp({ path: '/devices', node: nodeWith([browser(['acme']), phone(['lab'])]), keyStore: testKeyStore(), locale: 'ja' })
    expect(await screen.findByText('Labには、まだ登録されていません')).toBeInTheDocument()
    expect(screen.getByText(/Labで決定したりメッセージを送ったりするには、Labでも登録が必要です。/)).toBeInTheDocument()
  })
})

describe('approving from a device that belongs to some of the orgs', () => {
  it('distinguishes same-name orgs for the approval, the wait and the registration request', async () => {
    const node = nodeWith([browser(['acme']), phone(['lab'])])
    const me = await createApiClient((request) => node.handle(request)).me()
    const orgs = me.orgs.map((org) => ({ ...org, label: 'Workshop' }))
    const client = createApiClient(async (request) =>
      new URL(request.url).pathname === '/api/me' ? Response.json({ ...me, orgs }) : node.handle(request),
    )
    const key = await deviceKeyOf(await generateKeyPair())
    await client.calls(deviceChangeCalls).requestDevice({ label: 'Tablet', publicKey: key.publicKey })
    renderApp({ path: '/devices', node, client, keyStore: testKeyStore() })
    expect(await screen.findByText('Approving adds it in Workshop (acme).')).toBeInTheDocument()
    expect(screen.getByText('It still waits in Workshop (lab): approve it there from a device that is added in Workshop (lab).')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Request registration in Workshop (lab)' })).toBeInTheDocument()
  })

  it('keeps the safety advice and the remaining organization after approval is held', async () => {
    const node = nodeWith([browser(['acme']), phone(['lab'])])
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === '/api/devices/changes') return Response.json({ outcome: 'pending' })
      return node.handle(request)
    })
    const key = await deviceKeyOf(await generateKeyPair())
    await client.calls(deviceChangeCalls).requestDevice({ label: 'Tablet', publicKey: key.publicKey })
    renderApp({ path: '/devices', node, client, keyStore: testKeyStore() })
    await userEvent.setup().click(await screen.findByRole('button', { name: 'The codes match: approve it' }))
    expect(await screen.findByText('Tablet is waiting for the organization’s signature')).toBeInTheDocument()
    expect(screen.getByText(/It still waits in Lab/)).toBeInTheDocument()
    expect(screen.getByText(/The code is the check/)).toBeInTheDocument()
    expect(screen.queryByLabelText('Pairing code of Tablet')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'The codes match: approve it' })).not.toBeInTheDocument()
  })

  it('names, before the tap, the org it adds the device to and the one where it keeps waiting, and the request stays until the last org holds it', async () => {
    const user = userEvent.setup()
    // The new device asks; this browser is a device of Acme only, the phone of Lab only.
    const node = nodeWith([browser(['acme']), phone(['lab'])])
    const newKey = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Tablet', publicKey: newKey.publicKey })
    renderApp({ path: '/devices', node, keyStore: testKeyStore() })
    await screen.findByLabelText('Pairing code of Tablet')
    expect(screen.getByText('Approving adds it in Acme.')).toBeInTheDocument()
    expect(screen.getByText(/It still waits in Lab: approve it there from a device that is added in Lab\./)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'The codes match: approve it' }))
    await screen.findByText('Tablet is added.')
    const list = await createApiClient((request) => node.handle(request)).devices()
    expect(list.orgs.find((one) => one.org === 'acme')?.devices.map((one) => one.label)).toEqual(['Browser', 'Tablet'])
    expect(list.orgs.find((one) => one.org === 'lab')?.devices.map((one) => one.label)).toEqual(['Phone'])
    // Lab still lacks it, so the request is still listed for a device of Lab to finish.
    expect(list.requests.map((one) => one.label)).toEqual(['Tablet'])
    await refreshQueries()
    await waitFor(() => expect(screen.queryByRole('button', { name: 'The codes match: approve it' })).toBeInTheDocument())
  })
})
