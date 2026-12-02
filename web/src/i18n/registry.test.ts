import { catalogOf, registerWords } from './registry'

describe('the catalog as far as it is loaded', () => {
  it('gives the words of an area that was loaded, in the language asked', () => {
    expect(catalogOf('en').nav.desk).toBe('Decisions')
    expect(catalogOf('ja').nav.desk).toBe('インボックス')
  })

  it('fails on an area nobody has loaded, and names it and what to import', () => {
    expect(() => (catalogOf('en') as unknown as Record<string, unknown>).nowhere).toThrow(/words of "nowhere" are not loaded.*i18n\/areas\/nowhere/)
  })

  it('takes an area that no list names: registering its words is all it takes to be in the catalog', () => {
    const words = { greeting: 'Hello' }
    registerWords('zzFixture' as never, { en: words as never, ja: { greeting: 'こんにちは' } as never })
    expect((catalogOf('en') as unknown as Record<string, unknown>).zzFixture).toBe(words)
    expect(Object.keys(catalogOf('ja'))).toContain('zzFixture')
  })

  it('takes an area said twice, as when two pages import the same module', () => {
    const words = catalogOf('en').install
    registerWords('install', { en: words, ja: catalogOf('ja').install })
    expect(catalogOf('en').install).toBe(words)
  })
})
