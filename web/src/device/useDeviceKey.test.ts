// @vitest-environment jsdom
import { memoryKeyStore } from '../test/render'
import { keyLoadsEnded, settledDeviceKey } from './useDeviceKey'

describe('the device key loads that a screen leaves behind', () => {
  it('end before a test may clear the storage: a load asked for and not waited for has noted the key by then', async () => {
    void settledDeviceKey(memoryKeyStore())
    expect(window.localStorage.getItem('agency.deviceKeyMade')).toBeNull()
    await keyLoadsEnded()
    expect(window.localStorage.getItem('agency.deviceKeyMade')).toBe('yes')
  })

  it('are nothing to wait for when none is asked for', async () => {
    await expect(keyLoadsEnded()).resolves.toBeUndefined()
  })
})
