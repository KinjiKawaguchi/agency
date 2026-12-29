// The web owns the wording. Check the packaged Android copies, or regenerate them with --write.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const keys = [
  'title', 'search', 'filter', 'kindsLabel', 'kinds.all', 'kinds.request', 'kinds.sign',
  'filters.places', 'filters.froms', 'filters.sort', 'filters.sortRecent', 'filters.sortWaiting',
  'applied.label', 'applied.clear', 'applied.none', 'card.hitFirst', 'card.hitDocument', 'card.hitOption',
  'card.signOnRoot', 'loading', 'empty.title', 'empty.text', 'noMatch.title', 'noMatch.text', 'noMatch.clear',
  'failed.title', 'failed.retry', 'bar.close', 'bar.label', 'bar.decideOrComment', 'bar.comment', 'bar.sheet',
  'detail.back', 'detail.onlyThisTeam', 'detail.nothingOpen', 'detail.missing', 'detail.missingUnread', 'card.othersLineUnnamed', 'box.options', 'box.recommended',
  'box.replyLabel', 'box.decide', 'box.reply', 'box.comment', 'box.needOption',
  'thread.label', 'thread.you', 'thread.jumpToFirst', 'thread.foldOlder',
  'confirm.label', 'confirm.title', 'confirm.commentOnly', 'confirm.skip', 'confirm.send', 'confirm.cancel',
  'decided.title', 'decided.commentOnly', 'decided.failed', 'decided.resend', 'decided.discard', 'decided.discardNote', 'decided.discardWordsNote',
  'decided.retryingNow', 'decided.refusedLead', 'decided.expired',
  'decided.unconfirmed', 'decided.signInEnded',
  'settings.title', 'settings.label', 'settings.onNote', 'settings.offNote', 'settings.hint',
  'explanation.changed', 'explanation.changedRead',
  'explanation.background', 'explanation.about', 'explanation.whyNow', 'explanation.ifNobodyDecides',
  'explanation.terms', 'explanation.source', 'explanation.recommended', 'explanation.effectBetter',
  'explanation.effectWorse', 'explanation.deltaTo', 'explanation.done', 'explanation.todo',
  'explanation.pageDrawing', 'explanation.pageNotDrawn', 'explanation.pageEnded', 'explanation.pageMoved', 'explanation.pageSlow',
  'explanation.pageLoadAgain',
]
// The web says which teams could not be read in one line; this app says it for each team, in words of its own.
const replicaWords = {
  en: {
    'replica.staleCopy': 'Showing a copy of this team from {when}. Its node could not be reached: {reason}',
    'replica.neverRead': 'This team’s node has not been read yet: {reason}',
    'replica.staleCopyFor': 'Showing a copy of this team from {when}. {cause}',
    'replica.neverReadFor': 'This team has not been read yet. {cause}',
  },
  ja: {
    'replica.staleCopy': 'このチームは {when} に読んだ写しを表示しています。チームのノードに接続できません: {reason}',
    'replica.neverRead': 'このチームのノードはまだ読めていません: {reason}',
    'replica.staleCopyFor': 'このチームは {when} に読んだ写しを表示しています。{cause}',
    'replica.neverReadFor': 'このチームは、まだ読めていません。{cause}',
  },
}
const templates = {
  'box.overLimit': ['{most}', '{over}'],
  'confirm.chose': ['{choice}'], 'confirm.note': ['{text}'],
  'decided.resendFor': ['{title}'], 'decided.discardFor': ['{title}'],
  'decided.retryingAt': ['{when}'],
  'explanation.caution': ['{author}'], 'explanation.page': ['{author}'], 'explanation.pageLoadAgainIn': ['{seconds}'],
  summary: ['{requests}', '{waiting}'], 'filters.orgAll': ['{org}'], 'applied.query': ['{words}'],
  'applied.drop': ['{what}'], 'applied.results': ['{shown}', '{all}'], 'applied.matching': ['{shown}'],
  'card.from': ['{name}'], 'card.hit': ['{who}'],
  'detail.from': ['{name}', '{when}'], 'box.commentLabel': ['{from}'],
  'box.decideWith': ['{option}'], 'box.replyWith': ['{option}'],
  'thread.showOlder': ['{count}'], 'thread.chose': ['{choice}'], 'thread.readDocument': ['{characters}'],
}
// The count sentence above the list, which the web no longer draws (#2028): the app keeps it in these words until its own screen drops it.
const nativeTemplates = {
  en: { summary: (requests, waiting) => `Requests for you: ${requests}. Participants waiting for a reply: ${waiting}.` },
  ja: { summary: (requests, waiting) => `あなた宛てのリクエストが ${requests} 件あります。メンバー ${waiting} 人が返信を待っています。` },
}
// The words of an approval of a held change, which the web has none of (a browser never approves a change that adds a key): the pairing code of the key a change adds and where that key is kept, in the
// glossary's words and the custody names the talk screen uses.
const approvalWords = {
  en: {
    'root.keyCode': 'Pairing code: {code}', 'root.keyCustody': 'Where its key is kept: {custody}',
    'root.custody.hardware': 'hardware', 'root.custody.browser': 'a browser profile', 'root.custody.file': 'a file',
  },
  ja: {
    'root.keyCode': '照合コード: {code}', 'root.keyCustody': '鍵の保管場所: {custody}',
    'root.custody.hardware': 'ハードウェア', 'root.custody.browser': 'ブラウザのプロファイル', 'root.custody.file': 'ファイル',
  },
}
// The button of a decision that waits for the sign-in, which the web has none of (a browser reloads the page): the iPhone app's words.
const signInWords = {
  en: { 'decided.signInAgain': 'Sign in again' },
  ja: { 'decided.signInAgain': 'サインインし直す' },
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

// The codes of the protocol's list (docs/protocol.md, "Reason codes"), in its order, and `unknown` for a code a newer node writes.
const reasonCodes = ['couldNotReach', 'refused', 'notServed', 'badAnswer', 'notAsked', 'unknown']
// The held-change sentences the web words in Japanese beyond addMember, addDevice, removeDevice and renameDevice, by the key they have in `rootChanges.held`.
const heldKinds = ['claimSeat', 'setAim', 'changeAim', 'clearAim', 'setTarget', 'changeTarget', 'clearTarget', 'setUnitBudget', 'changeUnitBudget', 'clearUnitBudget', 'addKpi', 'talkWithBrowsers', 'talkWithHardwareOnly', 'unitChange']
const lookup = (root, path) => path.split('.').reduce((object, key) => object[key], root)
for (const locale of ['en', 'ja']) {
  const { inbox: webInbox } = await import(new URL(`../../web/src/i18n/${locale}/inbox.ts`, import.meta.url))
  const inbox = { ...webInbox, ...nativeTemplates[locale] }
  const { app, time } = await import(new URL(`../../web/src/i18n/${locale}/shell.ts`, import.meta.url))
  // The places of a request's page (docs/glossary.md, "Place", "Page's recommendation"), from the web's own area of them.
  const { pagePlaces } = await import(new URL(`../../web/src/i18n/${locale}/pagePlaces.ts`, import.meta.url))
  const desk = await readFile(new URL(`../../web/src/i18n/${locale}/desk.ts`, import.meta.url), 'utf8')
  const rootChanges = await readFile(new URL(`../../web/src/i18n/${locale}/rootChanges.ts`, import.meta.url), 'utf8')
  // These four functions are plain template literals; fail if their shape changes.
  const rootWords = ['addMember', 'addDevice', 'removeDevice', 'renameDevice'].map(key => {
    const template = rootChanges.match(new RegExp(`${key}: [^\\n]+=> \x60([^\x60]+)\x60,`))?.[1]
    assert(template, `${locale}: review the ${key} wording function`)
    return [`root.${key}`, template.replace(/\$\{(label|member|device)\}/g, '{$1}')]
  })
  // The kinds beyond those four (agency#3829): Japanese only, since English shows the node's own English for them. Each is a one-line template of the web's `rootChanges.held`.
  const heldWords = locale === 'ja' ? heldKinds.map(key => {
    const template = rootChanges.match(new RegExp(`\\n    ${key}: [^\\n]+=> \x60([^\x60]+)\x60,`))?.[1]
    assert(template, `${locale}: review the held ${key} wording function`)
    return [`root.${key}`, template.replace(/\$\{(\w+)\}/g, '{$1}')]
  }) : []
  // The words inside a new KPI's sentence: what it is measured in and which way is better.
  if (locale === 'ja') {
    const { rootChanges: { held } } = await import(new URL(`../../web/src/i18n/${locale}/rootChanges.ts`, import.meta.url))
    heldWords.push(...Object.entries(held.kpiUnits).map(([unit, word]) => [`root.kpiUnit.${unit}`, word]),
      ...Object.entries(held.kpiBetter).map(([way, word]) => [`root.kpiBetter.${way}`, word]))
  }
  const refusedNoReason = desk.match(/\brefused: [^\n]+=> `([^`]+): \$\{reason\}`/)?.[1]
  assert(refusedNoReason, `${locale}: review the paper.refused wording function`)
  const entries = [
    ...rootWords,
    ...heldWords,
    ...Object.entries(approvalWords[locale]),
    ...Object.entries(signInWords[locale]),
    ['time.unknown', time.unknown],
    ['explanation.mockBy', inbox.explanation.mock('{author}')],
    ['decided.refusedNoReason', refusedNoReason + (locale === 'ja' ? '。' : '.')],
    ['recent.underMinute', desk.match(/underMinute: '([^']+)'/)?.[1]],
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
    // When the node gave a code the app knows, the cause is the code's own sentence (`app.reasonCodes`) and none of the node's text is drawn.
    ...Object.entries(replicaWords[locale]),
    ...reasonCodes.map(code => [`reasonCode.${code}`, app.reasonCodes[code]]),
    ['places.label', pagePlaces.placeLabel],
    ['places.wholeRequest', pagePlaces.wholeRequest],
    ['places.comments', pagePlaces.comments(0)],
    ['places.none', pagePlaces.none],
    ['places.notInPage', pagePlaces.notInPage],
    // The recommendation decides nothing: only Decide here does, signed in this app, as the confirmation says it.
    ['places.recommends', pagePlaces.recommends('{author}', '{option}').replace(locale === 'ja' ? 'このブラウザ' : 'this browser', locale === 'ja' ? 'このアプリ' : 'this app')],
    ['places.recommendsMark', pagePlaces.recommendsMark],
    ['thread.aboutPlace', inbox.thread.aboutPlace('{heading}')],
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
await import('./settings-words.mjs')
