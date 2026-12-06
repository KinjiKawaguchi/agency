// The web owns the wording. Check the packaged Android copies, or regenerate them with --write.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const keys = [
  'title', 'search', 'filter', 'kindsLabel', 'kinds.all', 'kinds.decision', 'kinds.question', 'kinds.sign',
  'filters.places', 'filters.froms', 'filters.sort', 'filters.sortRecent', 'filters.sortWaiting',
  'applied.label', 'applied.clear', 'applied.none', 'card.hitFirst', 'card.hitDocument', 'card.hitOption',
  'card.signOnRoot', 'loading', 'empty.title', 'empty.text', 'noMatch.title', 'noMatch.text', 'noMatch.clear',
  'failed.title', 'failed.retry', 'bar.close', 'bar.label', 'bar.decideOrComment', 'bar.comment', 'bar.sheet',
  'detail.back', 'detail.onlyThisTeam', 'detail.nothingOpen', 'card.othersLineUnnamed', 'box.options', 'box.recommended',
  'box.replyLabel', 'box.decide', 'box.reply', 'box.comment', 'box.needOption',
  'thread.label', 'thread.you', 'thread.jumpToFirst', 'thread.foldOlder',
  'confirm.label', 'confirm.title', 'confirm.commentOnly', 'confirm.skip', 'confirm.send', 'confirm.cancel',
  'decided.title', 'decided.commentOnly', 'decided.failed', 'decided.resend', 'decided.discard', 'decided.failedNote',
  'settings.title', 'settings.label', 'settings.onNote', 'settings.offNote', 'settings.hint',
  'explanation.changed', 'explanation.changedRead',
  'explanation.background', 'explanation.about', 'explanation.whyNow', 'explanation.ifNobodyDecides',
  'explanation.terms', 'explanation.source', 'explanation.recommended', 'explanation.effectBetter',
  'explanation.effectWorse', 'explanation.deltaTo', 'explanation.done', 'explanation.todo',
]
const templates = {
  'box.overLimit': ['{most}', '{over}'],
  'confirm.chose': ['{choice}'], 'confirm.note': ['{text}'],
  'decided.resendFor': ['{title}'], 'decided.discardFor': ['{title}'],
  'explanation.caution': ['{author}'],
  summary: ['{requests}', '{waiting}'], 'filters.orgAll': ['{org}'], 'applied.query': ['{words}'],
  'applied.drop': ['{what}'], 'applied.results': ['{shown}', '{all}'], 'applied.matching': ['{shown}'],
  'card.from': ['{name}'], 'card.hit': ['{who}'],
  'detail.from': ['{name}', '{when}'], 'box.commentLabel': ['{from}'],
  'box.decideWith': ['{option}'], 'box.replyWith': ['{option}'],
  'thread.showOlder': ['{count}'], 'thread.chose': ['{choice}'], 'thread.readDocument': ['{characters}'],
}
// Native decision states without a shared web wording entry.
const decisionWords = {
  "en": {
    "decided.expired": "This decision was signed more than seven days ago. Discard it and decide again.",
    "decided.unexpected": "The result of sending could not be confirmed. It may have reached the team. If it did, deciding again is refused.",
    "decided.discardNote": "Discarding it puts the request back in the list, with what you wrote.",
    "decided.signIn": "Your sign-in expired. Sign in again and this decision is sent."
  },
  "ja": {
    "decided.expired": "署名から 7 日を過ぎています。破棄して、もう一度決めてください。",
    "decided.unexpected": "送信の結果を確認できませんでした。届いている場合があります。届いていたときは、もう一度決めても、受け付けられません。",
    "decided.discardNote": "破棄すると、書いた内容つきでリクエストが一覧に戻ります。",
    "decided.signIn": "サインインの有効期限が切れました。もう一度サインインすると、この決定を送ります。"
  }
}
// The count sentence above the list, which the web no longer draws (#2028): the app keeps it in these words until its own screen drops it.
const nativeTemplates = {
  en: { summary: (requests, waiting) => `Requests for you: ${requests}. Participants waiting for a reply: ${waiting}.` },
  ja: { summary: (requests, waiting) => `あなた宛てのリクエストが ${requests} 件あります。メンバー ${waiting} 人が返信を待っています。` },
}
// Fixed UI words follow the glossary; request content and wire identifiers are not catalogs.
const checkEnglishWorkWords = (value, name) => assert(
  !/\b(?:tickets?|epics?|sub[- ]?tickets?)\b/i.test(value),
  `${name}: English UI uses Task, Project and Sub-task; see docs/glossary.md`,
)
// Hold the check itself: approved labels pass, and each replaced label must be refused.
for (const word of ['Task', 'Tasks', 'Project', 'Projects', 'Sub-task', 'Sub-tasks']) checkEnglishWorkWords(word, 'fixture')
for (const word of ['Ticket', 'tickets', 'EPIC', 'Epics', 'Sub-ticket', 'Sub-tickets', 'Subticket']) {
  assert.throws(() => checkEnglishWorkWords(word, 'fixture'), /English UI uses Task, Project and Sub-task/)
}
const appWords = await readFile(new URL('../app/src/main/res/values/strings.xml', import.meta.url), 'utf8')
for (const match of appWords.matchAll(/<(string|item)\b[^>]*>([\s\S]*?)<\/\1>/g)) {
  checkEnglishWorkWords(match[2], 'app English resources')
}

const lookup = (root, path) => path.split('.').reduce((object, key) => object[key], root)
for (const locale of ['en', 'ja']) {
  const { inbox: webInbox } = await import(new URL(`../../web/src/i18n/${locale}/inbox.ts`, import.meta.url))
  const inbox = { ...webInbox, ...nativeTemplates[locale] }
  const { app } = await import(new URL(`../../web/src/i18n/${locale}/shell.ts`, import.meta.url))
  const desk = await readFile(new URL(`../../web/src/i18n/${locale}/desk.ts`, import.meta.url), 'utf8')
  const rootChanges = await readFile(new URL(`../../web/src/i18n/${locale}/rootChanges.ts`, import.meta.url), 'utf8')
  // These three functions are plain template literals; fail if their shape changes.
  const rootWords = ['addMember', 'addDevice', 'removeDevice'].map(key => {
    const template = rootChanges.match(new RegExp(`${key}: [^\\n]+=> \x60([^\x60]+)\x60,`))?.[1]
    assert(template, `${locale}: review the ${key} wording function`)
    return [`root.${key}`, template.replace(/\$\{(label|member|device)\}/g, '{$1}')]
  })
  const refusedNoReason = desk.match(/\brefused: [^\n]+=> `([^`]+): \$\{reason\}`/)?.[1]
  assert(refusedNoReason, `${locale}: review the paper.refused wording function`)
  const entries = [
    ...rootWords,
    ['explanation.mockBy', inbox.explanation.mock('{author}')],
    ['decided.refusedNoReason', refusedNoReason + (locale === 'ja' ? '。' : '.')],
    ...Object.entries(decisionWords[locale]),
    ['decided.refused', desk.match(/refusedDetail: [^\n]+=> `([^`]+)`/)?.[1]?.replace('${reason}', '{reason}')],
    // The same confirmation refers to this native app rather than the web browser.
    ['confirm.hint', inbox.confirm.hint.replace(locale === 'ja' ? 'このブラウザ' : 'this browser', locale === 'ja' ? 'このアプリ' : 'this app')],
    ['paper.noteLabelOpen', desk.match(/noteLabelOpen: '([^']+)'/)?.[1]],
    ...keys.map(key => [key, lookup(inbox, key)]),
    ...Object.entries(templates).map(([key, args]) => [key, lookup(inbox, key)(...args)]),
    ['applied.matching.one', inbox.applied.matching(1)],
    ...['posts', 'newReplies', 'waiting'].flatMap(key => [
      [`card.${key}.one`, inbox.card[key](1)], [`card.${key}.many`, inbox.card[key]('{count}')],
    ]),
    ['detail.blocked.one', inbox.detail.blocked(1)], ['detail.blocked.many', inbox.detail.blocked('{count}')],
    ['replica.staleCopy', app.replica.staleCopy('{when}', '{reason}')],
    ['replica.neverRead', app.replica.neverRead('{reason}')],
  ]
  assert(entries.every(([, value]) => typeof value === 'string'))
  if (locale === 'en') for (const [key, value] of entries) checkEnglishWorkWords(value, key)
  const expected = Object.fromEntries(entries)
  const path = new URL(`../inbox/src/main/resources/agency/inbox/${locale}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${locale}: run inbox-words.mjs --write after reviewing the web wording`)
  console.log(`${locale}: ${entries.length} inbox words match the web`)
}

await import('./talk-words.mjs')
await import('./org-words.mjs')
