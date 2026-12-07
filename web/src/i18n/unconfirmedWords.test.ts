import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { catalogOf } from './registry'
import './areas/all'

// `desk.inbox.decided.unconfirmed` is never drawn on the web or the iPhone (they send the same signed decision again, which the node keeps once): only the Android app says it. Its
// words are written once, here, so this keeps the Android app's copy (`android/inbox/.../<language>.json`) the same sentence; without it the key would read as a word nothing uses.
const ANDROID = join(process.cwd(), '../android/inbox/src/main/resources/agency/inbox')

describe.each(['en', 'ja'] as const)('the words of a result that could not be confirmed, in %s', (locale) => {
  it('are the Android app’s', () => {
    const android = JSON.parse(readFileSync(join(ANDROID, `${locale}.json`), 'utf8')) as Record<string, string>
    expect(android['decided.unconfirmed']).toBeDefined()
    expect(android['decided.unconfirmed']).toBe(catalogOf(locale).desk.inbox.decided.unconfirmed)
  })
})
