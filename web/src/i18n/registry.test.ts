import { catalogOf, registerWords } from './registry'

describe('the catalog as far as it is loaded', () => {
  it('gives the words of an area that was loaded, in the language asked', () => {
    expect(catalogOf('en').nav.desk).toBe('Decisions')
    expect(catalogOf('ja').nav.desk).toBe('あなた宛てのリクエスト')
  })

  it('fails on an area nobody has loaded, and names it and what to import', () => {
    expect(() => (catalogOf('en') as unknown as Record<string, unknown>).nowhere).toThrow(/words of "nowhere" are not loaded.*i18n\/areas\/nowhere/)
  })

  it('takes an area said twice, as when two pages import the same module', () => {
    const words = catalogOf('en').install
    registerWords('install', { en: words, ja: catalogOf('ja').install })
    expect(catalogOf('en').install).toBe(words)
  })
})
