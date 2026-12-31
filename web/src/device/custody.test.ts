import type { Custody, DeviceList, DeviceRequest } from '../api/clientApi'
import { claimOf, custodyOf, holdFor, isCustody, waitsForRoot } from './custody'

const RANKED: readonly Custody[] = ['file', 'browser', 'hardware']
const request = (custody?: string): DeviceRequest => ({ label: 'Tablet', publicKey: 'new-key', deviceId: 'd-1', pairingCode: 'aaaa-bbbb-cccc', requestedAt: '2026-11-24T11:59:00Z', ...(custody === undefined ? {} : { custody: custody as Custody }) })

describe('what a request says about where its device keeps its key', () => {
  it('is a custody this page knows, nothing, or a word it has none for', () => {
    expect(claimOf(request('browser'))).toEqual({ status: 'claims', custody: 'browser' })
    expect(claimOf(request())).toEqual({ status: 'none' })
    expect(claimOf(request('enclave'))).toEqual({ status: 'unknown', word: 'enclave' })
    expect(isCustody('toString')).toBe(false)
  })

  it('counts a device that says none as a file key', () => {
    expect(custodyOf({})).toBe('file')
    expect(custodyOf({ custody: 'hardware' })).toBe('hardware')
  })
})

describe('whether the root’s node holds an add', () => {
  it('holds it when the key that signs ranks below the key it adds, and only then', () => {
    expect(RANKED.flatMap((signer) => RANKED.filter((added) => waitsForRoot(signer, added)).map((added) => `${signer}>${added}`))).toEqual(['file>browser', 'file>hardware', 'browser>hardware'])
  })

  const list = (custody?: Custody): DeviceList => ({ orgs: [{ org: 'acme', devices: [{ id: 'd-me', label: 'Browser', publicKey: 'my-key', addedAt: '2026-11-01T00:00:00Z', ...(custody === undefined ? {} : { custody }) }] }], requests: [] })

  it('is told before the click: a browser that states none counts as a file key, so it holds a browser’s request', () => {
    expect(holdFor(list(), 'my-key', request('browser'))).toEqual({ signer: 'file', added: 'browser' })
    expect(holdFor(list('browser'), 'my-key', request('browser'))).toBeUndefined()
    expect(holdFor(list('browser'), 'my-key', request('hardware'))).toEqual({ signer: 'browser', added: 'hardware' })
    expect(holdFor(list('hardware'), 'my-key', request('hardware'))).toBeUndefined()
  })

  it('holds nothing for a request that claims a file key, or nothing, or a word this page has none for', () => {
    for (const claimed of [undefined, 'file', 'enclave']) expect(holdFor(list(), 'my-key', request(claimed)), `claimed ${claimed}`).toBeUndefined()
  })
})
