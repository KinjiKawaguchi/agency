import { browserHere } from './browserHere'

const chromium = (names: string[], mobile = false) => ({ vendor: 'Google Inc.', userAgentData: { brands: ['Chromium', ...names].map((brand) => ({ brand })), mobile } })

describe('the browser this page is open in', () => {
  it.each([
    ['Chrome', chromium(['Google Chrome', 'Not A;Brand']), 'chrome'],
    ['Edge', chromium(['Microsoft Edge']), 'edge'],
    ['another browser made from Chromium', chromium(['Opera']), 'other'],
    ['Chrome on a phone, whose windows are others', chromium(['Google Chrome'], true), 'other'],
    ['Safari', { vendor: 'Apple Computer, Inc.' }, 'safari'],
    ['Firefox', { vendor: '' }, 'other'],
  ] as const)('knows %s', (_, self, expected) => {
    expect(browserHere(self)).toBe(expected)
  })
})
