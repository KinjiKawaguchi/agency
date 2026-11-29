import type { Custody, Device, DeviceList, DeviceRequest } from '../api/clientApi'
import { addChangeFor } from './changes'
import { claimOf, custodyOf, custodyToSign, holdFor, isCustody, waitsForRoot } from './custody'

const RANKED: readonly Custody[] = ['file', 'browser', 'hardware']
const request = (custody?: string): DeviceRequest => ({ label: 'Tablet', publicKey: 'new-key', deviceId: 'd-1', pairingCode: 'aaaa-bbbb-cccc', requestedAt: '2026-11-24T11:59:00Z', ...(custody === undefined ? {} : { custody: custody as Custody }) })
const AT = new Date('2026-11-24T12:00:00Z')
/** The device an add names. */
const added = (custody?: string): Device => addChangeFor(request(custody), 'acme', 'alice', AT).device as Device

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

describe('the custody an approving device signs into the add', () => {
  it('is never higher than the request claimed: not for any claim, and not for a word it has none for', () => {
    const rank = (custody: Custody | undefined): number => (custody === undefined ? 0 : RANKED.indexOf(custody))
    for (const claimed of [undefined, 'file', 'browser', 'hardware', 'enclave', 'toString'] as const) {
      const claimedRank = claimed !== undefined && isCustody(claimed) ? rank(claimed) : 0
      expect(rank(custodyToSign(claimOf(request(claimed)))), `claimed ${claimed}`).toBeLessThanOrEqual(claimedRank)
    }
  })

  it('is what the request claimed, so that a browser’s claim is signed as a browser and never as hardware', () => {
    expect(added('browser').custody).toBe('browser')
    expect(added('hardware').custody).toBe('hardware')
    expect(added('file').custody).toBe('file')
  })

  it('says nothing when the request said nothing, or said what this page has no word for', () => {
    expect('custody' in added()).toBe(false)
    expect('custody' in added('enclave')).toBe(false)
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
