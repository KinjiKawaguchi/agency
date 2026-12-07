// The wording guard: it refuses web wording it cannot turn into the same Rust words, and names stale files.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { generate, readCrate, readWeb, rustFormat, rustLiteral, stale } from './inbox-words.mjs'

const web = await readWeb(new URL('../../web/', import.meta.url))

// A copy of one locale's wording with one entry replaced; the web's objects stay untouched.
const replaced = (inbox, key, value) => {
  const [head, ...rest] = key.split('.')
  return { ...inbox, [head]: rest.length === 0 ? value : replaced(inbox[head], rest.join('.'), value) }
}
const withEnglish = (key, value) => [replaced(web[0], key, value), web[1]]

test('the checked-in Rust words match the web sources', async () => {
  const expected = generate(web)
  assert.deepEqual(stale(expected, await readCrate(Object.keys(expected))), [])
})

test('a stale Rust file is named', () => {
  const expected = generate(web)
  const edited = { ...expected, 'templates.rs': expected['templates.rs'].replace('Remove {what}', 'Drop {what}') }
  assert.deepEqual(stale(expected, edited), ['templates.rs'])
})

test('a changed web wording changes the generated words', () => {
  const changed = generate(withEnglish('failed.retry', 'Try again'))
  assert.deepEqual(stale(generate(web), changed), ['labels.rs'])
  assert.match(changed['labels.rs'], /Self::English => "Try again",/)
})

test('a template that drops its value is refused', () => {
  assert.throws(() => generate(withEnglish('applied.drop', () => 'Remove')), /drops what/)
})

test('a template that branches on its value is refused', () => {
  const results = (shown, all) => (shown === 0 ? 'Nothing matches.' : `${shown} of ${all} requests match.`)
  assert.throws(() => generate(withEnglish('applied.results', results)), /branches on 0/)
})

test('a template that branches on a text value is refused', () => {
  const orgAll = org => (org === '' ? 'All' : `${org} (all)`)
  assert.throws(() => generate(withEnglish('filters.orgAll', orgAll)), /branches on $/m)
})

test('a count that groups its digits is refused', () => {
  const posts = count => (count === 1 ? '1 post' : `${count.toLocaleString('en')} posts`)
  assert.throws(() => generate(withEnglish('card.posts', posts)), /branches on 1234/)
})

test('a count with its own zero wording is refused', () => {
  const posts = count => (count === 0 ? 'No posts' : count === 1 ? '1 post' : `${count} posts`)
  assert.throws(() => generate(withEnglish('card.posts', posts)), /branches on 0/)
})

test('a count keeps its singular apart from the plural', () => {
  const english = generate(web)['templates.rs']
  assert.match(english, /Self::English => if count == 1 \{ "1 post"\.to_owned\(\) \} else \{ format!\("\{count\} posts"\) \}/)
})

test('a missing web wording is refused', () => {
  assert.throws(() => generate([replaced(web[0], 'failed', {}), web[1]]), /no wording failed\.title/)
})

test('control characters and lone surrogates are refused', () => {
  assert.throws(() => rustLiteral('Read\nagain'), /control character/)
  assert.throws(() => rustLiteral('Read\u007fagain'), /control character/)
  assert.throws(() => rustLiteral('Read \ud800'), /lone surrogate/)
  assert.equal(rustLiteral('“a” \\ "b"'), '"“a” \\\\ \\"b\\""')
})

test('braces in a wording stay literal text in the format string', () => {
  assert.equal(rustFormat(org => `{${org}} {}`, [['org', '&str']]), 'format!("{{{org}}} {{}}")')
})

test('a changed sentence is the web\'s with one word replaced, and the web\'s word is found once', () => {
  const generated = generate(web)['labels.rs']
  assert.match(generated, /Self::English => "[^"]*signed in this app, then sent/)
  assert.match(generated, /Self::Japanese => "このアプリで署名してから/)
  assert.match(generated, /send with Ctrl \+ Enter\."/)
  // The app has the setting the hint points at, so the web's clause stays.
  assert.match(generated, /until you choose below not to be asked again\."/)
  assert.match(generated, /下で表示しないことを選ぶまで、決めるたびに出ます。"/)
  // The off setting says the exception, and the Japanese hint quotes the check box's words exactly as the confirmation reads them.
  assert.match(generated, /signs and sends at once, except after you have read a changed explanation/)
  assert.match(generated, /書き直された説明を読んだあとは、この設定にかかわらず確認が出ます。"/)
  const skipJapanese = web[1].confirm.skip
  assert.ok(generated.includes(`「${skipJapanese}」を入れると`), 'the hint quotes the check box in full')
  assert.throws(() => generate(withEnglish('confirm.hint', 'Signed here.')), /does not hold this browser exactly once/)
  assert.throws(() => generate(withEnglish('box.keys', 'Send with ⌘ + Enter, or ⌘ + Return.')), /does not hold ⌘ exactly once/)
})
