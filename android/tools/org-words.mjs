// The tree pane uses the web's approved org words; no native wording fork.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
const lookup = (root, path) => path.split('.').reduce((value, key) => value[key], root)
for (const language of ['en', 'ja']) {
  const { orgUnits: words } = await import(new URL(`../../web/src/i18n/${language}/orgUnits.ts`, import.meta.url))
  const { app } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const expected = {
    ...Object.fromEntries(['treeLabel', 'above', 'loading', 'empty.title', 'empty.text', 'oldNode.title', 'oldNode.text']
      .map(key => [key, lookup(words, key)])),
    fold: words.fold('{name}'), unfold: words.unfold('{name}'), level: words.level('{count}'),
    showMore: words.showMore('{shown}', '{rest}'),
    'moreAbove.one': words.moreAbove(1), 'moreAbove.many': words.moreAbove('{count}'),
    readFailed: app.pageLoad.failed, retry: inbox.failed.retry,
  }
  assert(Object.values(expected).every(value => typeof value === 'string'))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/org_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected)
  console.log(`${language}: ${Object.keys(expected).length} organization words match`)
}
