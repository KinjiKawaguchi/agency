import { createFormatters } from './format'

// Every format the browser is asked to make, by its kind.
let made: string[]

beforeEach(() => {
  made = []
  const counted = <Kind extends 'DateTimeFormat' | 'NumberFormat'>(kind: Kind) =>
    new Proxy(Intl[kind], {
      construct(target, given: never[]) {
        made.push(kind)
        return Reflect.construct(target, given) as object
      },
    })
  vi.stubGlobal('Intl', { DateTimeFormat: counted('DateTimeFormat'), NumberFormat: counted('NumberFormat') })
})
afterEach(() => vi.unstubAllGlobals())

describe('the formats of a language', () => {
  it('are made when they are first used, and once', () => {
    const fmt = createFormatters('en', () => Date.parse('2026-01-10T12:00:00Z'))
    expect(made).toEqual([])
    // The first request of the inbox says how long ago it was raised, and waits for no format.
    expect(fmt.relative('2026-01-10T09:00:00Z', 'now')).toBe('3 hours ago')
    expect(fmt.integer(3)).toBe('3')
    expect(made).toEqual([])
    expect(fmt.relative('2023-04-15T12:00:00Z', 'now')).toBe('1,001 days ago')
    expect(made).toEqual(['NumberFormat'])
    expect([fmt.integer(12345), fmt.money(1234)]).toEqual(['12,345', '$1,234'])
    expect(made).toEqual(['NumberFormat'])
    expect([fmt.shortDate('2026-11-25'), fmt.shortDate('2026-11-26')]).toEqual(['Nov 25', 'Nov 26'])
    expect(made).toEqual(['NumberFormat', 'DateTimeFormat'])
  })
})
