import vectors from '../../../../../testdata/vectors.json' with { type: 'json' }
import type { DeviceList, DeviceRequest } from '@/api/clientApi'
import { deviceIdIn, enrollmentOf, orgsLacking, requestsFromOthers } from './enrollment'

describe('where this device stands', () => {
  const MINE = vectors.device.publicKey
  const OTHER = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='
  const device = (id: string, publicKey: string) => ({ id, label: id, publicKey, addedAt: '2026-11-24T12:00:00Z' })
  const list = (orgs: DeviceList['orgs'], requests: DeviceRequest[] = []): DeviceList => ({ orgs, requests })
  const asked: DeviceRequest = { label: 'Phone', publicKey: OTHER, deviceId: 'd-000000000000', pairingCode: '0000-0000-0000', requestedAt: '2026-11-24T12:00:00Z' }

  it('is enrolled once any org lists its key, under the id that org gave it', () => {
    expect(enrollmentOf(MINE, list([{ org: 'acme', devices: [device('d-1', OTHER)] }, { org: 'lab', devices: [device('d-2', MINE)] }]))).toEqual({ status: 'enrolled', deviceId: 'd-2', lacking: ['acme'], request: undefined })
  })

  it('is enrolled in every org it is listed in: nothing lacks it, and no request is shown for it', () => {
    expect(enrollmentOf(MINE, list([{ org: 'acme', devices: [device('d-1', MINE)] }, { org: 'lab', devices: [device('d-2', MINE)] }]))).toEqual({ status: 'enrolled', deviceId: 'd-1', lacking: [], request: undefined })
  })

  it('is enrolled in one org and asks for the others: the orgs that lack it, and the request that waits', () => {
    const own: DeviceRequest = { ...asked, publicKey: MINE }
    expect(enrollmentOf(MINE, list([{ org: 'acme', devices: [device('d-1', MINE)] }, { org: 'lab', devices: [device('d-9', OTHER)] }], [own]))).toEqual({ status: 'enrolled', deviceId: 'd-1', lacking: ['lab'], request: own })
  })

  it('is pending while its request waits, and none when it has not asked', () => {
    expect(enrollmentOf(OTHER, list([{ org: 'acme', devices: [] }], [asked]))).toEqual({ status: 'pending', request: asked })
    expect(enrollmentOf(MINE, list([{ org: 'acme', devices: [] }], [asked]))).toEqual({ status: 'none' })
  })

  it('signs only for an org that holds its key', () => {
    const state = list([{ org: 'acme', devices: [device('d-1', MINE)] }, { org: 'lab', devices: [] }])
    expect(deviceIdIn(state, MINE, 'acme')).toBe('d-1')
    expect(deviceIdIn(state, MINE, 'lab')).toBeUndefined()
    expect(deviceIdIn(state, MINE, 'nowhere')).toBeUndefined()
  })

  it('adds a new device to every org that lacks it, and offers only requests from others', () => {
    const state = list([{ org: 'acme', devices: [device('d-1', MINE)] }, { org: 'lab', devices: [device('d-1', MINE)] }, { org: 'new', devices: [] }], [asked])
    expect(orgsLacking(state, OTHER)).toEqual(['acme', 'lab', 'new'])
    expect(orgsLacking(state, MINE)).toEqual(['new'])
    expect(requestsFromOthers(state, MINE)).toEqual([asked])
    expect(requestsFromOthers(state, OTHER)).toEqual([])
  })
})
