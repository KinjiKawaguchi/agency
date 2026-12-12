import fc from 'fast-check'
import { libraryUrlOf } from './libraryUrl'

// The list of libraries a page may name is a list of whole strings, never of parsed addresses. What is held here: the forms that are on the list, a near miss of each that is not, and, for any string at
// all, that what is accepted is exactly what a browser would read the same way (the address does not change when it is parsed), on one of the three hosts, over https, with nothing in it but a path.

const HOSTS = ['cdn.jsdelivr.net', 'unpkg.com', 'cdnjs.cloudflare.com']

describe('the list of libraries a page may name', () => {
  it.each([
    ['https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js', 'script'],
    ['https://cdn.jsdelivr.net/npm/@acme/charts@2.0.0-beta.1/dist/charts.mjs', 'script'],
    ['https://unpkg.com/acme-counter@1.2.3/dist/counter.css', 'style'],
    ['https://cdnjs.cloudflare.com/ajax/libs/acme-style/3.4.5/acme.min.css', 'style'],
    ['https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/fonts/acme.woff2', 'font'],
  ])('takes %s as a %s', (url, kind) => {
    expect(libraryUrlOf(url)).toEqual({ url, kind })
  })

  it('takes the address without the white space around it', () => {
    expect(libraryUrlOf('  https://unpkg.com/acme@1.0.0/a.js\n')?.url).toBe('https://unpkg.com/acme@1.0.0/a.js')
  })

  it.each([
    ['a version range', 'https://cdn.jsdelivr.net/npm/acme@^1.2.3/a.js'],
    ['a tag', 'https://cdn.jsdelivr.net/npm/acme@latest/a.js'],
    ['no version', 'https://cdn.jsdelivr.net/npm/acme/a.js'],
    ['a short version', 'https://cdn.jsdelivr.net/npm/acme@1.2/a.js'],
    ['http', 'http://cdn.jsdelivr.net/npm/acme@1.2.3/a.js'],
    ['a protocol-relative address', '//cdn.jsdelivr.net/npm/acme@1.2.3/a.js'],
    ['another host', 'https://cdn.example.test/npm/acme@1.2.3/a.js'],
    ['a host that only starts like one', 'https://cdn.jsdelivr.net.example.test/npm/acme@1.2.3/a.js'],
    ['a user in the host', 'https://cdn.jsdelivr.net@example.test/npm/acme@1.2.3/a.js'],
    ['a user before the host', 'https://user@cdn.jsdelivr.net/npm/acme@1.2.3/a.js'],
    ['a port', 'https://cdn.jsdelivr.net:8443/npm/acme@1.2.3/a.js'],
    ['an upper-case host', 'https://CDN.jsdelivr.net/npm/acme@1.2.3/a.js'],
    ['a query', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js?x=1'],
    ['a fragment', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js#x'],
    ['a parent segment', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/../../other@1.0.0/a.js'],
    ['a dot segment', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/./a.js'],
    ['a parent segment in the file path', 'https://unpkg.com/acme@1.0.0/../a.js'],
    ['a parent segment after a directory', 'https://unpkg.com/acme@1.0.0/dist/../a.js'],
    ['a parent segment on cdnjs', 'https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/../a.js'],
    ['a name that is two dots on cdnjs', 'https://cdnjs.cloudflare.com/ajax/libs/../1.0.0/a.js'],
    ['an encoded dot', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/%2e%2e/a.js'],
    ['a backslash', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a\\b.js'],
    ['an empty segment', 'https://cdn.jsdelivr.net/npm/acme@1.2.3//a.js'],
    ['a file that is not code', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a.html'],
    ['a file with no extension', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a'],
    ['a source map', 'https://cdn.jsdelivr.net/npm/acme@1.2.3/a.js.map'],
    ['an npm name that starts with a dot', 'https://cdn.jsdelivr.net/npm/.acme@1.2.3/a.js'],
    ['the combined-files endpoint', 'https://cdn.jsdelivr.net/combine/npm/acme@1.2.3/a.js,npm/other@1.0.0/b.js'],
    ['the GitHub form', 'https://cdn.jsdelivr.net/gh/acme/app@1.2.3/a.js'],
    ['a cdnjs name that is a dot', 'https://cdnjs.cloudflare.com/ajax/libs/./1.0.0/a.js'],
    ['a data address', 'data:text/javascript,alert(1)'],
    ['a blob address', 'blob:https://cdn.jsdelivr.net/00000000-0000-0000-0000-000000000000'],
    ['a script address', 'javascript:alert(1)'],
    ['nothing', ''],
  ])('does not take %s', (_name, url) => {
    expect(libraryUrlOf(url)).toBeUndefined()
  })

  it('does not take an address longer than the bound, even in the right form, and takes one of exactly the bound', () => {
    const prefix = 'https://unpkg.com/acme@1.0.0/'
    const of = (length: number): string => `${prefix}${'a'.repeat(length - prefix.length - '.js'.length)}.js`
    expect(of(300)).toHaveLength(300)
    expect(libraryUrlOf(of(300))?.url).toBe(of(300))
    expect(libraryUrlOf(of(301))).toBeUndefined()
  })

  it('does not take a line break or a control character anywhere inside the address', () => {
    for (const bad of ['\n', '\r', '\t', '\u0000', '\u2028', '\u00a0']) {
      expect(libraryUrlOf(`https://unpkg.com/acme@1.0.0/a${bad}b.js`), JSON.stringify(bad)).toBeUndefined()
      expect(libraryUrlOf(`https://unpkg${bad}.com/acme@1.0.0/a.js`), JSON.stringify(bad)).toBeUndefined()
    }
  })

  /** Strings made of the pieces an address is made of and the pieces that change what a parser reads it as. */
  const pieces = ['https://', 'http://', '//', 'cdn.jsdelivr.net', 'unpkg.com', 'cdnjs.cloudflare.com', '/npm/', '/ajax/libs/', 'acme', '@', '@1.2.3', '@1.2.3-rc.1', '/', '/', '..', '.', '%2e', '%2F', '\\', '?x=1', '#y', ':8080', ':', 'a.js', '.css', '.woff2', '.mjs', ' ', '\t', '\u00ad', 'ＵＮＰＫＧ', '@acme/', '1.2.3', 'x']
  const addresses = fc.array(fc.constantFrom(...pieces), { minLength: 1, maxLength: 14 }).map((parts) => parts.join(''))
  const valid = ['https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js', 'https://unpkg.com/@acme/charts@2.0.0/a.css', 'https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/a.js']
  const nearValid = fc
    .record({ base: fc.constantFrom(...valid), at: fc.nat(120), piece: fc.constantFrom(...pieces, '\n', '\u0000', '%', '"', "'", '<', '>') })
    .map(({ base, at, piece }) => base.slice(0, at % (base.length + 1)) + piece + base.slice(at % (base.length + 1)))

  it('takes, for any string at all, only an address that is the same after a browser has parsed it, on one of the three hosts, over https, with a path and nothing else', () => {
    fc.assert(
      fc.property(fc.oneof(addresses, nearValid, fc.string({ maxLength: 120 })), (text) => {
        const library = libraryUrlOf(text)
        if (library === undefined) return true
        const parsed = new URL(library.url)
        return (
          parsed.href === library.url &&
          parsed.protocol === 'https:' &&
          HOSTS.includes(parsed.hostname) &&
          parsed.port === '' &&
          parsed.username === '' &&
          parsed.password === '' &&
          parsed.search === '' &&
          parsed.hash === '' &&
          parsed.pathname.split('/').slice(1).every((segment) => segment !== '' && segment !== '.' && segment !== '..')
        )
      }),
      { numRuns: 4_000 },
    )
  })

  it('takes every address that is built in one of the forms, and nothing else of the three hosts’ paths', () => {
    const name = fc.stringMatching(/^[a-z0-9][a-z0-9._-]{0,20}$/)
    const version = fc.tuple(fc.nat(99), fc.nat(99), fc.nat(99)).map((parts) => parts.join('.'))
    const file = fc.tuple(fc.array(fc.stringMatching(/^[A-Za-z0-9_-][A-Za-z0-9._-]{0,8}$/), { maxLength: 3 }), fc.stringMatching(/^[A-Za-z0-9_-]{1,10}$/), fc.constantFrom('js', 'mjs', 'css', 'woff2'))
    fc.assert(
      fc.property(name, version, file, (library, release, [directories, base, extension]) => {
        const path = [...directories.filter((segment) => !/^\.+$/.test(segment)), `${base}.${extension}`].join('/')
        for (const url of [`https://cdn.jsdelivr.net/npm/${library}@${release}/${path}`, `https://unpkg.com/${library}@${release}/${path}`, `https://cdnjs.cloudflare.com/ajax/libs/${library}/${release}/${path}`]) {
          if (url.includes('..')) continue
          if (libraryUrlOf(url)?.url !== url) return false
        }
        return true
      }),
      { numRuns: 1_000 },
    )
  })
})
