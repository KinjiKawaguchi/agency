import type { DeviceList } from '../api/clientApi'
import { DEVICES_LIVE_MS, POLL_MS } from '../api/queries'
import type { DeviceKey } from '@/entities/device-key'
import { noticePollMs } from './noticePoll'

const PUBLIC_KEY = 'A'.repeat(43) + '='
const key = { status: 'ready', key: { publicKey: PUBLIC_KEY } as DeviceKey } as const
const listed = (devices: string[], requests: string[] = []): DeviceList =>
  ({ orgs: [{ org: 'acme', devices: devices.map((publicKey) => ({ id: 'd-1', label: 'Browser', publicKey, addedAt: '2026-11-24T12:00:00Z' })) }], requests: requests.map((publicKey) => ({ label: 'Browser', publicKey, requestedAt: '2026-11-24T12:00:00Z' })) }) as unknown as DeviceList

describe('how often the notice to add this device reads the list', () => {
  it('is often while the key is not added, asking or not, so the notice changes when it asks and goes when it is approved', () => {
    expect(noticePollMs(key, listed([]))).toBe(DEVICES_LIVE_MS)
    expect(noticePollMs(key, listed([], [PUBLIC_KEY]))).toBe(DEVICES_LIVE_MS)
  })

  it('is the usual pace once the key is added', () => {
    expect(noticePollMs(key, listed([PUBLIC_KEY]))).toBe(POLL_MS)
  })

  it('is the usual pace before the list is read, and while there is no key to add', () => {
    expect(noticePollMs(key, undefined)).toBe(POLL_MS)
    for (const state of [{ status: 'loading' }, { status: 'unsupported' }, { status: 'failed', reason: 'no' }] as const) expect(noticePollMs(state, listed([])), state.status).toBe(POLL_MS)
  })
})
