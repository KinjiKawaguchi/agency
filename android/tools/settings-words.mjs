// The settings screen uses the web's words for its groups, its way back and the one line each row says of itself.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
// Web catalogs use extensionless TypeScript imports; resolve them without changing the web's module boundary.
registerHooks({ resolve(specifier, context, next) {
  if (specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier) && context.parentURL?.includes('/web/src/i18n/')) {
    return next(`${specifier}.ts`, context)
  }
  return next(specifier, context)
} })
for (const language of ['en', 'ja']) {
  const { settingsScreen: words } = await import(new URL(`../../web/src/i18n/${language}/settingsScreen.ts`, import.meta.url))
  const expected = {
    back: words.back,
    ...Object.fromEntries(['security', 'connections', 'org', 'notices', 'input', 'look'].map(key => [`groups.${key}`, words.groups[key]])),
    'about.voice': words.about.voice,
    'about.node': words.about.node,
    'rows.node': words.rows.node,
    'values.unreadable': words.values.unreadable,
    'values.connected': words.values.connected,
    'node.address': words.node.address,
    'node.version': words.node.version,
    'node.state': words.node.state,
  }
  assert(Object.values(expected).every(value => typeof value === 'string' && value !== ''))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/settings_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${language}: review and run settings-words.mjs --write`)
  console.log(`${language}: ${Object.keys(expected).length} settings words match`)
}
