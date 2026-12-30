// Talk uses the web catalog and the agreed native signing-state wording.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const native = {
  en: {
    "voice.microphone": "Microphone access is not allowed. Allow it for this app in Android settings to speak. You can keep typing.",
    "voice.network": "The speech recognition service did not answer. You can keep typing.",
    "voice.unsupported": "This app cannot recognize this language here. Pick the other one, or keep typing.",
    "voice.mode": "How speech is turned into text",
    "voice.local": "On this Android device",
    "voice.service": "Default speech recognition service",
    "voice.serviceNamed": "Default speech recognition service ({app})",
    "voice.localUnavailable": "This Android device cannot turn speech into text itself.",
    "voice.serviceUnavailable": "The default speech recognition service is not available. You can keep typing.",
    "voice.unavailable": "This app cannot turn speech into text.",
    "voice.onDevice": "What you say is turned into text on this Android device, without sending it away.",
    "voice.checking": "Checking where this app turns speech into text.",
    "voice.note": "This Android’s default speech recognition service may send audio away to turn what you say into text. This app may receive the audio, but does not read it, keep it or send it anywhere. Only text reaches your home node, and only when you send the message.",
    "voice.noteNamed": "This Android’s default speech recognition service ({app}) may send audio away to turn what you say into text. This app may receive the audio, but does not read it, keep it or send it anywhere. Only text reaches your home node, and only when you send the message.",

    'host.unreadable': 'The messages kept in this app could not be read. You cannot send until they are. What you wrote is kept.',
    'host.unexpected': 'The message may have reached the home node. It is not sent again by itself. Read the conversation before sending again.',
    'host.signIn': 'Your sign-in expired. Sign in again and this message is sent.',
    searching: 'Searching…', searchHint: 'Names, teams and messages',
    searchFailed: 'The search could not be run.',
    'composer.draftNotKept': 'This draft is not kept in this app. If you close this screen, what you wrote is lost.',
    'composer.draftNotRead': 'The draft kept in this app could not be read. Writing a new one replaces it.',
    'composer.draftKeptClaim': 'What you wrote is kept.',
    'composer.signingFailed': 'The message could not be signed. What you wrote is kept. Try again.',
    'composer.keepingFailed': 'The message could not be kept in this app, so it was not sent. Your text is still in the field. Try again.',
    'composer.cannotAdd': 'Add this app to write to an agent. What you wrote is kept.',
    'composer.add': 'Add this app',
    'composer.unavailable': 'This app cannot use the key that signs messages. You can still read the conversation. What you wrote is kept.',
    'composer.signIn': 'Your sign-in expired. Sign in again. What you wrote is kept.',
    'composer.custodyTakes': 'This team takes messages only from a key kept in {taken}. This app’s key is kept in {own}, so what you send is shown as not delivered.',
  },
  ja: {
    "voice.microphone": "マイクの使用が許可されていません。話すには、Android の設定でこのアプリに許可してください。入力は続けられます。",
    "voice.network": "音声認識サービスから応答がありませんでした。入力は続けられます。",
    "voice.unsupported": "このアプリでは、この言語を認識できません。もう一方の言語を選ぶか、入力を続けてください。",
    "voice.mode": "文字にする方法",
    "voice.local": "この Android の中",
    "voice.service": "標準の音声認識サービス",
    "voice.serviceNamed": "標準の音声認識サービス（{app}）",
    "voice.localUnavailable": "この Android の中では、話した言葉を文字にできません。",
    "voice.serviceUnavailable": "標準の音声認識サービスは、いま使えません。入力は続けられます。",
    "voice.unavailable": "このアプリは、話した言葉を文字にできません。",
    "voice.onDevice": "話した言葉を、外へ送らず、この Android の中で文字にします。",
    "voice.checking": "このアプリが、どこで話した言葉を文字にするかを調べています。",
    "voice.note": "この Android の標準の音声認識サービスは、話した言葉を文字にするため、音声を外へ送る場合があります。このアプリは、音声を受け取ることがあっても、読まず、残さず、どこへも送りません。ホームノードへ届くのは文字だけで、メッセージを送ったときだけです。",
    "voice.noteNamed": "この Android の標準の音声認識サービス（{app}）は、話した言葉を文字にするため、音声を外へ送る場合があります。このアプリは、音声を受け取ることがあっても、読まず、残さず、どこへも送りません。ホームノードへ届くのは文字だけで、メッセージを送ったときだけです。",

    'host.unreadable': 'このアプリに残したメッセージを読み込めませんでした。読み込めるまで、送れません。書いた内容は残してあります。',
    'host.unexpected': 'このメッセージは、ホームノードに届いている場合があります。自動では送り直しません。送り直す前に、チャットを読み直してください。',
    'host.signIn': 'サインインが切れています。サインインし直すと、このメッセージを送ります。',
    searching: '検索しています…', searchHint: '名前、チーム、メッセージ',
    searchFailed: '検索できませんでした。',
    'composer.draftNotKept': '下書きをこのアプリに残せていません。この画面を閉じると、書いた内容は消えます。',
    'composer.draftNotRead': 'このアプリに残した下書きを読めませんでした。新しく書くと、置き換わります。',
    'composer.draftKeptClaim': '書いた内容は残してあります。',
    'composer.signingFailed': 'メッセージに署名できませんでした。書いた内容は残してあります。もう一度試してください。',
    'composer.keepingFailed': 'メッセージをこのアプリに残せなかったため、送っていません。書いた内容は入力欄にあります。もう一度試してください。',
    'composer.cannotAdd': 'エージェントにメッセージを送るには、このアプリを登録してください。書いた内容は残してあります。',
    'composer.add': 'このアプリを登録',
    'composer.unavailable': 'このアプリでは、メッセージに署名する鍵を使えません。チャットは読めます。書いた内容は残してあります。',
    'composer.signIn': 'サインインの有効期限が切れました。もう一度サインインしてください。書いた内容は残してあります。',
    'composer.custodyTakes': 'このチームがメッセージを受け取るのは、鍵を{taken}に置いたブラウザやアプリからだけです。このアプリの鍵は{own}にあるため、送った内容は「届きませんでした」と表示されます。',
  },
}
// The key's sentence names this app where the web names the browser, as the iPhone app names the iPhone: the same sentence but for the name.
const browserNames = { en: ['This browser’s ', 'This app’s '], ja: ['このブラウザの', 'このアプリの'] }
const custodyLine = (language, line) => {
  const [web, own] = browserNames[language]
  assert(line.startsWith(web), `${language}: review the key's refusal sentence, which no longer names the browser first`)
  return own + line.slice(web.length)
}
const lookup = (root, path) => path.split('.').reduce((value, key) => value[key], root)
for (const language of ['en', 'ja']) {
  const { settingsScreen } = await import(new URL(`../../web/src/i18n/${language}/settingsScreen.ts`, import.meta.url))
  const { talk: webTalk } = await import(new URL(`../../web/src/i18n/${language}/talk.ts`, import.meta.url))
  const { orgUnits } = await import(new URL(`../../web/src/i18n/${language}/orgUnits.ts`, import.meta.url))
  const { talkNative } = await import(new URL(`../../web/src/i18n/${language}/talkNative.ts`, import.meta.url))
  const talk = { ...webTalk, ...talkNative, head: { ...webTalk.head, ...talkNative.head } }
  const { talkRefusal: refusal } = await import(new URL(`../../web/src/i18n/${language}/talkRefusal.ts`, import.meta.url))
  const deskSource = await readFile(new URL(`../../web/src/i18n/${language}/desk.ts`, import.meta.url), 'utf8')
  const tray = Object.fromEntries(['sendAgain', 'discard', 'unreachable'].map(key => {
    const match = deskSource.match(new RegExp(`\\b${key}: '([^']+)'`))
    assert(match, `${language}: review the tray ${key} word`)
    return [key, match[1]]
  }))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { app, nav } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const iconSource = await readFile(new URL(`../../web/src/i18n/${language}/icons.ts`, import.meta.url), 'utf8')
  const icons = ['search', 'filter', 'close', 'refresh', 'send'].map(key => {
    // These icon words are plain literals; a changed shape asks for a wording review.
    const match = iconSource.match(new RegExp(`\\b${key}: '([^']+)'`))
    assert(match, `${language}: review the ${key} icon word`)
    return [`icon.${key}`, match[1]]
  })
  const expected = {
    'settings.input': settingsScreen.groups.input,
    ...Object.fromEntries(['on', 'off', 'unavailable'].map(key => [`voice.value.${key}`, settingsScreen.values[key]])),
    ...Object.fromEntries(['use', 'language', 'agree', 'agreed'].map(key => [`voice.${key}`, settingsScreen.voice[key]])),
    'voice.japanese': settingsScreen.voice.languages['ja-JP'], 'voice.english': settingsScreen.voice.languages['en-US'],
    'voice.offTitle': talk.voice.offTitle, 'voice.failed': talk.voice.problems.failed,
    ...Object.fromEntries(['list', 'unavailable', 'empty', 'teamsMissing', 'awaitingReply', 'noConversation',
      'back', 'reading', 'nothingWritten', 'notFound', 'away', 'youWrote',
      'states.working', 'states.idle', 'states.away', 'head.teams', 'head.noMatch', 'held']
      .map(key => [key, lookup(talk, key)])),
    ...Object.fromEntries(icons), ...native[language],
    'host.sendAgain': tray.sendAgain, 'host.discard': tray.discard, 'host.stopped': tray.unreachable,
    // A message that is on its way to the home node, or taken by it and not yet read back in its conversation: the web's word for it.
    'host.sending': talk.keptState.sending,
    'message.queued': talk.message.queued('{label}'), 'message.queuedAway': talk.message.queuedAway('{label}'),
    'message.unknown': talk.message.unknown,
    // A send the home node turned down, with no reason kept: the web's line for a write it did not accept.
    'host.refused': app.writeFailure(talk.composer.notSent, app.writeNotAccepted),
    // Why the team's node did not take a message: the web's sentence for each refusal (`talkRefusal`), never the node's own.
    'refusal.lead': refusal.lead,
    ...Object.fromEntries(Object.entries(refusal.lines).map(([kind, line]) => [`refusal.lines.${kind}`, kind === 'custody' ? custodyLine(language, line) : line])),
    'refusal.runtimeBecause': refusal.runtimeBecause('{reason}'),
    ...Object.fromEntries(Object.entries(refusal.runtimeReasons).map(([reason, words]) => [`refusal.reasons.${reason}`, words])),
    noReplyYet: talk.noReplyYet,
    'nav.inbox': nav.desk, 'nav.talk': nav.talk,
    'nav.organization': nav.organization, 'nav.settings': nav.settings, 'nav.label': nav.label,
    'conversation.readFailed': talk.readFailed,
    // What a composer says when the text holds a character it cannot send (`messageTextProblem` in the client module, HIDDEN).
    ...Object.fromEntries(['hidden', 'sending', 'custodyOff', 'custodyNames.hardware', 'custodyNames.browser', 'custodyNames.file']
      .map(key => [`composer.${key}`, lookup(talk.composer, key)])),
    ...Object.fromEntries(['field', 'placeholder', 'messageTo'].map(key => [`composer.${key}`, talk.composer[key]('{label}')])),
    'composer.sendWith': talk.composer.sendWith('Ctrl'),
    'composer.count': talk.composer.count('{used}', '{most}'),
    'composer.tooLong': talk.composer.tooLong('{most}'),
    'composer.loading': app.loading,
    // Said to a screen reader while the agent list is read again at the person's request.
    loading: app.loading,
    ...Object.fromEntries(['conversationWith', 'awayTitle', 'waitingFor', 'team'].map(key => [key, talk[key]('{label}')])),
    earlier: talk.earlier('{count}'), toFirst: talk.toFirst,
    // The icon beside an agent of the organization screens that opens its conversation, named for that agent.
    talkToNamed: orgUnits.talkToNamed('{label}'),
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
  for (const key of ['voice.note', 'voice.noteNamed'])
    assert(!/never receives|届くことはなく/.test(expected[key]), 'Android may receive ignored audio buffers')
  assert(Object.values(expected).every(value => typeof value === 'string'))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/talk_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${language}: review and run talk-words.mjs --write`)
  console.log(`${language}: ${Object.keys(expected).length} talk words match`)
}
