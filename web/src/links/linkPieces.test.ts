import { linkPieces } from './linkPieces'
import { openableUrl } from './linkTarget'

/** The written text of each link in `text`, in order. */
const links = (text: string): string[] => linkPieces(text).flatMap((piece) => (piece.href === undefined ? [] : [piece.text]))

describe('the links of authored text', () => {
  it('makes a link of an http or https address and keeps the text as it was written', () => {
    const text = 'see https://example.com/a now'
    expect(linkPieces(text)).toEqual([
      { text: 'see ', href: undefined },
      { text: 'https://example.com/a', href: 'https://example.com/a' },
      { text: ' now', href: undefined },
    ])
    expect(links('see http://example.com and HTTPS://Example.com/x')).toEqual(['http://example.com', 'HTTPS://Example.com/x'])
    expect(linkPieces('https://example.com/a first')).toEqual([
      { text: 'https://example.com/a', href: 'https://example.com/a' },
      { text: ' first', href: undefined },
    ])
    expect(linkPieces('nothing to open here')).toEqual([{ text: 'nothing to open here', href: undefined }])
    expect(linkPieces('')).toEqual([])
  })

  it('leaves out the punctuation that ends a sentence and a closing bracket the address did not open', () => {
    const cases: Array<[string, string]> = [
      ['see https://example.com/a.', 'https://example.com/a'],
      ['(https://example.com/a)', 'https://example.com/a'],
      ['https://example.com/a, then', 'https://example.com/a'],
      ['https://example.com/a。次へ', 'https://example.com/a'],
      ['https://example.com/w_(x) ok', 'https://example.com/w_(x)'],
      ['[go](https://example.com/a)', 'https://example.com/a'],
      ['[https://example.com/a]', 'https://example.com/a'],
      ['https://example.com/a)b c', 'https://example.com/a)b'],
      ['https://example.com/a]b c', 'https://example.com/a]b'],
      ['https://example.com/[a] c', 'https://example.com/[a]'],
    ]
    for (const [text, link] of cases) expect(links(text), text).toEqual([link])
  })

  it('makes no link of another scheme', () => {
    for (const text of ['javascript:alert(1)', 'mailto:a@example.com', 'tel:123', 'file:///x', 'myapp://x', 'data:text/html,x', 'ftp://example.com/x']) {
      expect(links(`go ${text} now`), text).toEqual([])
      expect(openableUrl(text), text).toBeUndefined()
    }
  })

  it('makes no link of an address with a user name or password, or an escape, bracket or backslash in its host', () => {
    const texts = [
      'https://example.com@evil.test/x', 'https://user:pass@evil.test/', 'https://@evil.test', 'https://google.com%2Eevil.test/', 'https://google.com%40evil.test/',
      'https://evil.test%2F.google.com/', 'https://evil.test%23.google.com/', 'https://evil.test%3F.google.com', 'https://%65vil.test/', 'https://example.com%/',
      'http://exa%6dple.com/x', 'https://[::1]/', 'https://example.com:/x', 'https://example.com:80a/', 'https://example.com:123456/', 'https://exa_mple.com/',
      'https://-.test', 'https://a..test/', 'https://.test/', 'https://-a.test/', 'https://a-.test/', 'https:///x', 'https://a.b-/', 'https://a.-b.test./',
      'https://./', 'https://example.com:-1/',
    ]
    for (const text of texts) {
      expect(links(`see ${text} now`), text).toEqual([])
      expect(openableUrl(text), text).toBeUndefined()
    }
  })

  it('makes no link of a host that a backslash follows', () => {
    expect(links('https://good.test\\@evil.test/x')).toEqual([])
    expect(openableUrl('https://good.test\\@evil.test/x')).toBeUndefined()
  })

  it('makes no link of a host that is a number in any form but four decimal parts', () => {
    const texts = [
      'https://0x7f.1/', 'https://2130706433/', 'https://127.1/', 'https://017700000001/', 'https://0x7f000001/', 'https://0x7f.0.0.1/', 'https://1.2.3/', 'https://01.2.3.4/',
      'https://256.1.1.1/', 'https://1.2.3.4./', 'https://1.2.3.4.5/', 'https://8/', 'https://0x/', 'https://1.2.3.0x4/', 'https://example.0x1/', 'https://example.12/',
    ]
    for (const text of texts) expect(links(text), text).toEqual([])
  })

  it('makes no link to this machine, a private, link-local, shared or reserved network, or a name that is not the internet’s', () => {
    const texts = [
      'http://127.0.0.1/', 'http://127.255.255.254:8080/x', 'http://10.0.0.5/x', 'http://10.255.255.255/', 'http://172.16.0.1/', 'http://172.31.255.255/', 'http://192.168.1.1/',
      'http://169.254.169.254/', 'http://0.0.0.0/', 'http://0.1.2.3/', 'http://localhost/', 'http://LOCALHOST:8080/', 'http://a.localhost/', 'http://localhost./', 'http://x.y.LocalHost/',
      'http://100.64.0.0/', 'http://100.100.100.100/', 'http://100.127.255.255/', 'http://198.18.0.1/', 'http://198.19.255.255/', 'http://224.0.0.1/', 'http://239.255.255.250/',
      'http://240.0.0.1/', 'http://255.255.255.255/', 'http://250.1.2.3:8080/x', 'http://buildbox/', 'http://buildbox./', 'http://BUILDBOX:8080/x', 'http://printer.local/',
      'http://a.b.LOCAL/', 'http://local/', 'http://home.arpa/', 'http://router.home.arpa/', 'http://app.internal/', 'http://internal/', 'http://nas.lan/', 'http://lan/',
    ]
    for (const text of texts) expect(links(text), text).toEqual([])
  })

  it('links a public host next to each of those ranges and names', () => {
    const texts = [
      'http://100.63.255.255/', 'http://100.128.0.0/', 'http://198.17.255.255/', 'http://198.20.0.0/', 'http://223.255.255.255/', 'https://example.com/', 'https://local.example.com/',
      'https://notlocal.test/', 'https://lan.example.org/', 'https://internal.example.org/', 'https://x.myhome.arpa/', 'https://a.b/', 'https://8.8.8.8/', 'http://172.15.255.255/',
      'http://172.32.0.1/', 'https://192.169.0.1/', 'https://169.255.0.1/', 'https://1.2.3.4:8080/x', 'https://localhost.example.com/', 'https://notlocalhost.test/',
      'https://0.example.com/', 'https://example.com:8080/x', 'https://example.com:8/x', 'http://Example.COM./x', 'https://a-b.example.com/p%20q?x=%2F#f%23',
      'https://8.18.0.1/', 'https://8.19.0.1/', 'https://10.0.0.1.example.com/',
    ]
    for (const text of texts) expect(links(text), text).toEqual([text])
  })

  it('makes a link of an address that ends in its host only when Unicode White_Space, the end, sentence punctuation or a closing bracket follows', () => {
    // Every character of the Basic Multilingual Plane after a host: outside ASCII, only Unicode White_Space lets the host end there; in ASCII, a character that
    // cannot be in an address is let through only when it is in the list. The White_Space characters are written out here as Unicode lists them
    // (PropList.txt), so that the test does not ask the code's own class what is white space.
    const WHITE_SPACE = new Set([0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x20, 0x85, 0xa0, 0x1680, ...Array.from({ length: 11 }, (_, at) => 0x2000 + at), 0x2028, 0x2029, 0x202f, 0x205f, 0x3000])
    const allowedAscii = new Set([' ', '\t', '\n', '\v', '\f', '\r', '"', '}'])
    const wrong: string[] = []
    for (let code = 0x09; code <= 0xffff; code += 1) {
      if (code >= 0xd800 && code <= 0xdfff) continue
      const char = String.fromCharCode(code)
      if (/[A-Za-z0-9\-._~:/?#[\]@!$&'()*+,;=%]/.test(char)) continue
      const expected = code < 0x80 ? allowedAscii.has(char) : WHITE_SPACE.has(code)
      for (const text of [`https://example.com${char}evil.test`, `https://example.com.${char}evil`]) {
        const isLink = links(text).length > 0
        if (isLink !== expected) wrong.push(`U+${code.toString(16).toUpperCase()}${isLink ? ' linked' : ' not linked'}`)
      }
    }
    // Every character that is decided wrongly is named, not only the first.
    expect(wrong).toEqual([])
    for (const char of ['\t', '\n', ' ']) expect(links(`https://example.com${char}x`), JSON.stringify(char)).toEqual(['https://example.com'])
    expect(links('go to https://example.com')).toEqual(['https://example.com'])
    expect(links('https://example.com:8080é')).toEqual([])
    expect(links('https://example.com/é')).toEqual(['https://example.com/'])
  })

  it('makes no link of a host that a letter or digit outside ASCII cuts, a dot before it or not', () => {
    for (const text of ['https://exаmple.com/x', 'https://日本語.jp/', 'https://a.bаd.com/', 'https://a.b.аd/', 'https://example.com٣/']) expect(links(text), text).toEqual([])
    expect(links('https://example.com/aを見て')).toEqual(['https://example.com/a'])
  })
})
