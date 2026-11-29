import { describe, expect, it, vi } from 'vitest'
import type { Custody, DeviceList, DeviceRequest } from '../api/clientApi'
import { TEST_DEVICE, TEST_DEVICE_ID } from '../test/testDevice'
import { approveRequest, type ApprovalWords } from './approve'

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
