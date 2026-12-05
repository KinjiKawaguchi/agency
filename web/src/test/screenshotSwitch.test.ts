import { keepsScreenshots } from './screenshotSwitch'

describe('whether the end-to-end tests keep their screenshots', () => {
  it('keeps them when nothing says otherwise, as on a developer machine', () => {
    expect(keepsScreenshots({})).toBe(true)
    expect(keepsScreenshots({ E2E_SCREENSHOTS: undefined })).toBe(true)
    expect(keepsScreenshots({ E2E_SCREENSHOTS: '' })).toBe(true)
  })

  it('keeps them when the run asks for them', () => {
    expect(keepsScreenshots({ E2E_SCREENSHOTS: '1' })).toBe(true)
  })

  it('leaves them out only for the value 0', () => {
    expect(keepsScreenshots({ E2E_SCREENSHOTS: '0' })).toBe(false)
    for (const value of ['false', 'no', 'off', '00', ' 0']) expect(keepsScreenshots({ E2E_SCREENSHOTS: value })).toBe(true)
  })
})
