// The tree pane uses the web's approved org words; no native wording fork.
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
const lookup = (root, path) => path.split('.').reduce((value, key) => value[key], root)
for (const language of ['en', 'ja']) {
  const { orgUnits: words } = await import(new URL(`../../web/src/i18n/${language}/orgUnits.ts`, import.meta.url))
  const { app, time } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { unitState: state } = await import(new URL(`../../web/src/i18n/${language}/unitState.ts`, import.meta.url))
  const expected = {
    'time.unknown': time.unknown,
    ...Object.fromEntries(['page.back', 'page.choose', 'page.notFound.title', 'page.notFound.text', 'page.tabs.state']
      .map(key => [key, lookup(words, key)])),
    'page.head': words.page.head('{name}'), 'page.tabsLabel': words.page.tabsLabel('{name}'),
    ...Object.fromEntries(['title', 'live', 'agents.title', 'agents.none', 'agents.unreadable', 'flow.title', 'flow.empty', 'flow.messageTo']
      .map(key => [`state.${key}`, lookup(state, key)])),
    ...Object.fromEntries(Object.entries(state.status).map(([key, value]) => [`state.status.${key}`, value])),
    'state.agents.since': state.agents.since('{time}'),
    'state.flow.unread': state.flow.unread(['{teams}']),
    'state.flow.from': state.flow.from('{from}', '{to}'),
    'state.flow.added': state.flow.added('{ref}'),
    'state.flow.addedFor': state.flow.addedFor('{ref}', '{who}'),
    'state.flow.changed': state.flow.changed('{ref}', '{from}', '{to}'),
    'state.flow.opened': state.flow.opened('{ref}'),
    'state.flow.merged': state.flow.merged('{ref}'),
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
