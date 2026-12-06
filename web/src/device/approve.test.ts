import { describe, expect, it, vi } from 'vitest'
import type { Custody, DeviceList, DeviceRequest } from '../api/clientApi'
import { TEST_DEVICE, TEST_DEVICE_ID } from '../test/testDevice'
import { approvalPlanOf, approveRequest, type ApprovalWords } from './approve'

const words: ApprovalWords = { accountUnknown: 'account unknown', claimsUnknown: 'claims unknown', nowhereToAdd: 'nowhere to add', pending: 'waits for the root key' }
const request = (custody?: string): DeviceRequest => ({
  label: 'Tablet',
  publicKey: 'new-key',
  deviceId: 'd-1',
  pairingCode: 'aaaa-bbbb-cccc',
  requestedAt: '2026-11-24T11:59:00Z',
  ...(custody === undefined ? {} : { custody: custody as Custody }),
})
/** One org that holds this device and not the new one. */
const list = (asked: DeviceRequest): DeviceList => ({
  orgs: [{ org: 'acme', devices: [{ id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, addedAt: '2026-11-01T00:00:00Z' }] }],
  requests: [asked],
})
const approve = (asked: DeviceRequest, { isAccountKnown = true } = {}) => {
  const submit = vi.fn().mockResolvedValue({ kind: 'signed' })
  const onWaiting = vi.fn()
  const account = isAccountKnown ? 'alice' : undefined
  return { submit, onWaiting, run: () => approveRequest({ api: { submitDeviceChange: submit }, request: asked, deviceKey: TEST_DEVICE, list: list(asked), account, words, onWaiting }) }
}

describe('approving a request that asked to be added', () => {
  it('never approves a request that names a custody this page has no word for, and signs and sends nothing, however it is called', async () => {
    for (const word of ['enclave', 'toString', '']) {
      const { submit, run } = approve(request(word))
      await expect(run(), `custody ${JSON.stringify(word)}`).rejects.toThrow('claims unknown')
      expect(submit).not.toHaveBeenCalled()
    }
  })

  it('approves a request that claims a custody it knows, or none, in each org that lacks the device', async () => {
    for (const custody of [undefined, 'file', 'browser']) {
      const { submit, run } = approve(request(custody))
      await expect(run(), `custody ${custody}`).resolves.toEqual([])
      expect(submit).toHaveBeenCalledTimes(1)
    }
  })

  it('says why it cannot go on when the account is not known, or no org lacks the device', async () => {
    const unknownAccount = approve(request('browser'), { isAccountKnown: false })
    await expect(unknownAccount.run()).rejects.toThrow('account unknown')
    expect(unknownAccount.submit).not.toHaveBeenCalled()
    const asked = request('browser')
    await expect(
      approveRequest({ api: { submitDeviceChange: vi.fn() }, request: asked, deviceKey: TEST_DEVICE, list: { orgs: [], requests: [asked] }, account: 'alice', words, onWaiting: vi.fn() }),
    ).rejects.toThrow('nowhere to add')
  })
})

describe('a request in an account of several orgs', () => {
  const held = (id: string, publicKey: string) => ({ id, label: id, publicKey, addedAt: '2026-11-01T00:00:00Z' })
  const mine = held(TEST_DEVICE_ID, TEST_DEVICE.publicKey)
  /** `acme` holds this device and the new one's other copy; `lab` holds only another device of the account; `club` holds the new key already. */
  const several = (asked: DeviceRequest): DeviceList => ({
    orgs: [
      { org: 'acme', devices: [mine] },
      { org: 'lab', devices: [held('d-other', 'other-key')] },
      { org: 'club', devices: [held('d-new', asked.publicKey)] },
    ],
    requests: [asked],
  })

  it('adds the device only to the orgs that lack it and that this device belongs to, and names the orgs that keep waiting', () => {
    const asked = request('browser')
    expect(approvalPlanOf(several(asked), asked, TEST_DEVICE.publicKey)).toEqual({ adds: [{ org: 'acme', signerId: TEST_DEVICE_ID }], waits: ['lab'] })
  })

  it('signs a change for each org it adds to and for none other', async () => {
    const asked = request('browser')
    const submit = vi.fn().mockResolvedValue({ kind: 'signed' })
    await expect(approveRequest({ api: { submitDeviceChange: submit }, request: asked, deviceKey: TEST_DEVICE, list: several(asked), account: 'alice', words, onWaiting: vi.fn() })).resolves.toEqual([])
    expect(submit).toHaveBeenCalledTimes(1)
    expect(submit.mock.calls[0]?.[0].body).toMatchObject({ org: 'acme', op: 'add' })
  })

  it('has nothing to add and nothing waiting when every org holds the key', () => {
    const asked = request('browser')
    const everywhere: DeviceList = { orgs: [{ org: 'acme', devices: [held('d-1', asked.publicKey)] }, { org: 'lab', devices: [held('d-1', asked.publicKey)] }], requests: [asked] }
    expect(approvalPlanOf(everywhere, asked, TEST_DEVICE.publicKey)).toEqual({ adds: [], waits: [] })
  })
})
