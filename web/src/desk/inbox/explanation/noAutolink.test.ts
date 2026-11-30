import { readFileSync } from 'node:fs'

// "No links" (protocol.md, "Rich requests"): a client makes no link of what an author wrote, and that includes the browser's own data detection, which turns a phone number, a date, an
// address or an e-mail address in a text into a link on an iPhone. The page says it does not, once, for every screen.
describe('the page of the app', () => {
  it('asks the browser to detect no phone number, date, address or e-mail address in what it shows', () => {
    const page = readFileSync('index.html', 'utf8')
    const meta = /<meta\s+name="format-detection"\s+content="([^"]*)"/.exec(page)
    expect(meta).not.toBeNull()
    const detected = (meta?.[1] ?? '').split(',').map((part) => part.trim())
    for (const kind of ['telephone=no', 'date=no', 'address=no', 'email=no']) expect(detected).toContain(kind)
  })
})
