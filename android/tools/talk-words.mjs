// Read-only talk uses the web catalog and the shared search-state wording.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const native = {
  en: {
    searching: 'Searching…', searchHint: 'Names, teams and messages',
    searchFailed: 'The search could not be run.',
  },
  ja: {
    searching: '検索しています…', searchHint: '名前、チーム、メッセージ',
    searchFailed: '検索できませんでした。',
  },
}
const lookup = (root, path) => path.split('.').reduce((value, key) => value[key], root)
for (const language of ['en', 'ja']) {
  const { talk } = await import(new URL(`../../web/src/i18n/${language}/talk.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { app, nav } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const iconSource = await readFile(new URL(`../../web/src/i18n/${language}/icons.ts`, import.meta.url), 'utf8')
  const icons = ['search', 'filter', 'close', 'refresh'].map(key => {
    // These icon words are plain literals; a changed shape asks for a wording review.
    const match = iconSource.match(new RegExp(`\\b${key}: '([^']+)'`))
    assert(match, `${language}: review the ${key} icon word`)
    return [`icon.${key}`, match[1]]
  })
  const expected = {
    ...Object.fromEntries(['list', 'unavailable', 'empty', 'teamsMissing', 'awaitingReply', 'noConversation',
      'back', 'reading', 'nothingWritten', 'notFound', 'away', 'youWrote',
      'states.working', 'states.idle', 'states.away', 'head.teams', 'head.noMatch', 'held']
      .map(key => [key, lookup(talk, key)])),
    ...Object.fromEntries(icons), ...native[language],
    'nav.inbox': nav.desk, 'nav.talk': nav.talk,
    'conversation.readFailed': talk.readFailed,
    // What a composer says when the text holds a character it cannot send (`messageTextProblem` in the client module, HIDDEN).
    'composer.hidden': talk.composer.hidden,
    ...Object.fromEntries(['conversationWith', 'awayTitle', 'waitingFor', 'team'].map(key => [key, talk[key]('{label}')])),
    earlier: talk.earlier('{count}'), toFirst: talk.toFirst,
    readFailed: app.pageLoad.failed, retry: inbox.failed.retry,
    open: talk.open('{label}'), missing: talk.missing('{org}', '{team}'),
    'last.message': talk.last('message', '{when}'), 'last.reply': talk.last('reply', '{when}'),
    'head.removeTeam': talk.head.removeTeam('{label}'), 'head.removeQuery': talk.head.removeQuery('{words}'),
    ...Object.fromEntries(['agents', 'waiting'].flatMap(key => [
      [`head.${key}.one`, talk.head[key](1, '{count}')],
      [`head.${key}.many`, talk.head[key](2, '{count}')],
    ])),
    'unread.one': inbox.card.newReplies(1), 'unread.many': inbox.card.newReplies('{count}'),
  }
  assert(Object.values(expected).every(value => typeof value === 'string'))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/talk_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${language}: review and run talk-words.mjs --write`)
  console.log(`${language}: ${Object.keys(expected).length} talk words match`)
}
