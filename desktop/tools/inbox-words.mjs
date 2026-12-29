// Generate the desktop's typed Rust inbox words from the web's English and Japanese wording,
// or check that the generated files still match it. No template is interpreted at run time:
// every web function is evaluated here and becomes a Rust method with typed arguments.
import assert from 'node:assert/strict'
import { readFile, writeFile } from 'node:fs/promises'
import { registerHooks } from 'node:module'
import { pathToFileURL } from 'node:url'

const labels = {
  title: 'title', search: 'search', filter: 'filter',
  request: 'kinds.request', signature: 'kinds.sign',
  places: 'filters.places', froms: 'filters.froms', clear: 'applied.clear',
  nothing_matches: 'applied.none', loading: 'loading',
  empty_title: 'empty.title', empty_text: 'empty.text',
  no_match_title: 'noMatch.title', no_match_text: 'noMatch.text', no_match_clear: 'noMatch.clear',
  failed_title: 'failed.title', retry: 'failed.retry', failed_unreachable: 'failed.unreachable',
  failed_refused: 'app.refused', failed_other: 'failed.other', back: 'detail.back', nothing_open: 'detail.nothingOpen',
  theme_light: 'settings.themeLight', theme_dark: 'settings.themeDark',
  // The hint of the confirmation's row quotes the check box's own words, as the confirmation reads them: the web says them so, and the desktop says what the web says.
  settings_hint: 'desk.inbox.settings.hint',
  root_unknown_change: 'rootChanges.unknownChange', just_now: 'time.justNow', time_unknown: 'time.unknown',
  only_this_team: 'detail.onlyThisTeam', sign_here: 'detail.signHere', copy: 'detail.copy', copied: 'detail.copied',
  you: 'thread.you', jump_to_first: 'thread.jumpToFirst', fold_older: 'thread.foldOlder',
  background: 'explanation.background', about: 'explanation.about', why_now: 'explanation.whyNow',
  if_nobody_decides: 'explanation.ifNobodyDecides', terms: 'explanation.terms',
  page_not_drawn: 'explanation.pageNotDrawn', mock_not_drawn: 'explanation.mockNotDrawn', source: 'explanation.source', recommended: 'explanation.recommended',
  done: 'explanation.done', to_do: 'explanation.todo',
  // The sign-in screen says these as the web does (its own sentences go in `signin.rs`).
  sign_in_unreachable: 'app.unreachable', sign_in_busy: 'app.writeBusy', sign_in_not_accepted: 'app.writeNotAccepted',
  // The decide box, its bottom bar and its confirmation, as the web says them.
  box_options: 'box.options', box_reply_label: 'box.replyLabel', box_decide: 'box.decide', box_reply: 'box.reply',
  box_comment: 'box.comment', box_need_option: 'box.needOption',
  bar_label: 'bar.label', bar_decide_or_comment: 'bar.decideOrComment', bar_comment: 'bar.comment',
  bar_sheet: 'bar.sheet', bar_close: 'bar.close',
  confirm_label: 'confirm.label', confirm_title: 'confirm.title', confirm_comment_only: 'confirm.commentOnly',
  confirm_skip: 'confirm.skip', confirm_send: 'confirm.send', confirm_cancel: 'confirm.cancel',
  explanation_changed: 'explanation.changed', explanation_read: 'explanation.changedRead',
  item_missing: 'detail.missing', refused_lead: 'decided.refusedLead',   sending: 'desk.tray.sending', note_label_open: 'desk.paper.noteLabelOpen', option_recommended: 'box.recommended',
  // What is said of a decision the node did not take: the web's head, then what happened.
  send_failed: 'desk.paper.sendFailed',
  // The button of a kept decision.
  kept_send_again: 'decided.resend',
  // The setting that turns the confirmation back on, and the button that opens it.
  settings_button: 'nav.settings', settings_title: 'desk.inbox.settings.title', settings_label: 'desk.inbox.settings.label',
  settings_on_note: 'desk.inbox.settings.onNote', settings_off_note: 'desk.inbox.settings.offNote',
}
// The web's sentence with a part of it changed for the desktop app (the app is not a browser, and it has no Command
// key): the web's own sentence is the source, and a change that finds its part not exactly once fails.
const changed = {
  confirm_hint: ['confirm.hint', [[['this browser', 'this app']], [['このブラウザ', 'このアプリ']]]],
  // Without the web's last sentence: a kept decision is sent again, not decided again.
  decision_not_known: ['decided.unconfirmed', [[[' If it did, deciding again is refused.', '']], [['届いていたときは、もう一度決めても、受け付けられません。', '']]]],
}
// A web function of the key that sends, given the desktop app's key (it has no Command key): the sentence is fixed when the words are generated.
const keyed = { box_keys: ['box.keys', 'Ctrl'] }
const templates = {
  write_failure: ['app.writeFailure', ['head', '&str'], ['tail', '&str']],
  org_all: ['filters.orgAll', ['org', '&str']], query: ['applied.query', ['words', '&str']],
  drop_condition: ['applied.drop', ['what', '&str']],
  results: ['applied.results', ['shown', 'usize'], ['all', 'usize']],
  root_add_member: ['rootChanges.addMember', ['label', '&str'], ['member', '&str']],
  root_add_device: ['rootChanges.addDevice', ['label', '&str'], ['member', '&str']],
  root_remove_device: ['rootChanges.removeDevice', ['device', '&str'], ['member', '&str']],
  root_rename_device: ['rootChanges.renameDevice', ['device', '&str'], ['label', '&str'], ['member', '&str']],
  from: ['detail.from', ['name', '&str'], ['when', '&str']], chose: ['thread.chose', ['choice', '&str']],
  read_document: ['thread.readDocument', ['characters', '&str']],
  caution: ['explanation.caution', ['author', '&str']], mock: ['explanation.mock', ['author', '&str']], page: ['explanation.page', ['author', '&str']],
  comment_label: ['box.commentLabel', ['from', '&str']], decide_with: ['box.decideWith', ['option', '&str']],
  reply_with: ['box.replyWith', ['option', '&str']], over_limit: ['box.overLimit', ['most', '&str'], ['over', '&str']],
  confirm_chose: ['confirm.chose', ['choice', '&str']], confirm_note: ['confirm.note', ['text', '&str']],
  // What is said of a decision the node's log holds as refused by the team.
  team_refused: ['desk.paper.refused', ['reason', '&str']],
}
const counts = { posts: 'card.posts', new_replies: 'card.newReplies', blocked: 'detail.blocked', show_older: 'thread.showOlder' }
// How long ago, in the browser's words: the web says these with Intl.RelativeTimeFormat
// (`fmt.relative` in web/src/i18n/format.ts), and the desktop has no browser to ask.
const relatives = { minutes_ago: 'minute', hours_ago: 'hour', days_ago: 'day' }
// The talk list, the reading of a conversation and the composer, as the web says them. What names the browser or its profile is not
// copied: the desktop says it of this app (`composer.rs` holds what the web has no counterpart for).
const talkLabels = {
  nav_label: 'nav.label', nav_inbox: 'nav.desk', nav_talk: 'nav.talk',
  app_unreachable: 'app.unreachable', app_refused: 'app.refused', app_could_not_answer: 'app.couldNotAnswer',
  talk_title: 'talk.title', talk_lead: 'talk.lead', talk_unavailable: 'talk.unavailable', talk_empty: 'talk.empty',
  talk_teams_missing: 'talk.teamsMissing', talk_list: 'talk.list', talk_awaiting_reply: 'talk.awaitingReply',
  talk_search_hint: 'talk.head.searchHint', talk_teams: 'talk.head.teams', talk_no_match: 'talk.head.noMatch',
  talk_no_conversation: 'talk.noConversation', state_working: 'talk.states.working', state_idle: 'talk.states.idle',
  state_away: 'talk.states.away', talk_back: 'talk.back', talk_choose: 'talk.choose', talk_read_again: 'talk.readAgain',
  talk_reading: 'talk.reading', talk_nothing_written: 'talk.nothingWritten', talk_away: 'talk.away',
  talk_to_first: 'talk.toFirst', talk_you_wrote: 'talk.youWrote', talk_written_again: 'talk.writtenAgain',
  talk_held: 'talk.held', talk_message_unknown: 'talk.message.unknown', talk_no_reply_yet: 'talk.noReplyYet',
  talk_not_found: 'talk.notFound', talk_read_failed: 'talk.readFailed',
  refusal_lead: 'talkRefusal.lead', refusal_expired: 'talkRefusal.lines.expired', refusal_takes_none: 'talkRefusal.lines.takesNone',
  refusal_owner_only: 'talkRefusal.lines.ownerOnly', refusal_no_agent: 'talkRefusal.lines.noAgent',
  refusal_runtime: 'talkRefusal.lines.runtime', refusal_node: 'talkRefusal.lines.node',
  refusal_signature: 'talkRefusal.runtimeReasons.signature', refusal_definition: 'talkRefusal.runtimeReasons.definition',
  refusal_malformed: 'talkRefusal.runtimeReasons.malformed',
  composer_hidden: 'talk.composer.hidden', composer_not_sent: 'talk.composer.notSent', composer_signing: 'talk.composer.sending',
  composer_custody_off: 'talk.composer.custodyOff', composer_write_again: 'talkRefusal.writeAgain',
  custody_hardware: 'talk.composer.custodyNames.hardware', custody_browser: 'talk.composer.custodyNames.browser',
  custody_file: 'talk.composer.custodyNames.file',
  // The notification of an agent's reply: its title is the app's name, and a node that hides titles has it said with no label.
  app_name: 'app.name', notice_reply_hidden: 'notices.hidden.reply',
}
const talkChanged = {
  refusal_custody: ['talkRefusal.lines.custody', [[['This browser’s key', 'This app’s key']], [['このブラウザの鍵', 'このアプリの鍵']]]],
  refusal_device: ['talkRefusal.runtimeReasons.device', [[['the browser or app that signs', 'the app that signs']], [['署名に使うブラウザとアプリが', '署名に使うアプリが']]]],
}
const talkTemplates = {
  talk_missing: ['talk.missing', ['org', '&str'], ['team', '&str']], talk_open: ['talk.open', ['label', '&str']],
  talk_conversation_with: ['talk.conversationWith', ['label', '&str']], talk_team: ['talk.team', ['label', '&str']],
  talk_away_title: ['talk.awayTitle', ['label', '&str']], talk_waiting_for: ['talk.waitingFor', ['label', '&str']],
  talk_earlier: ['talk.earlier', ['count', '&str']], talk_reply_from: ['talk.replyFrom', ['label', '&str']],
  talk_queued: ['talk.message.queued', ['label', '&str']], talk_queued_away: ['talk.message.queuedAway', ['label', '&str']],
  talk_query: ['talk.head.query', ['words', '&str']], talk_remove_query: ['talk.head.removeQuery', ['words', '&str']],
  talk_remove_team: ['talk.head.removeTeam', ['label', '&str']], refusal_runtime_because: ['talkRefusal.runtimeBecause', ['reason', '&str']],
  composer_field: ['talk.composer.field', ['label', '&str']], composer_placeholder: ['talk.composer.placeholder', ['label', '&str']],
  composer_send_with: ['talk.composer.sendWith', ['key', '&str']], composer_count: ['talk.composer.count', ['used', '&str'], ['most', '&str']],
  composer_too_long: ['talk.composer.tooLong', ['most', '&str']],
}
// A web function whose wording names the browser: the same swaps as `talkChanged`, in what the function says.
const talkChangedTemplates = {
  composer_cannot_add_in: ['talk.composer.cannotAddIn', [[], [['このブラウザは', 'このアプリは']]], ['org', '&str']],
}
// A web function that says one of several things by its first value: each thing is its own method, with that value fixed.
const talkFixed = {
  talk_last_message: ['talk.last', 'message', ['when', '&str']], talk_last_reply: ['talk.last', 'reply', ['when', '&str']],
  talk_last_held: ['talk.last', 'held', ['when', '&str']], talk_last_unknown: ['talk.last', 'unknown', ['when', '&str']],
}
// A web function of a count and the count written in digits (`shown`): the desktop writes the digits as it writes every count.
const talkShown = { talk_agents: 'talk.head.agents', talk_waiting: 'talk.head.waiting' }
// A web function of a count and a label: the label for one, the count for every other.
const talkLabelled = { notice_reply: 'notices.reply' }
const variants = ['English', 'Japanese']
const locales = ['en', 'ja']
const header = '// Generated by desktop/tools/inbox-words.mjs from web/src/i18n/{en,ja}/{inbox,shell,rootChanges,desk,talk,talkRefusal,notices}.ts and the runtime\'s Intl.RelativeTimeFormat.\n'
// Values every template is evaluated with, so that a branch on a value cannot hide behind the slot.
// 1234 catches a wording that groups digits (1,234).
const samples = { '&str': ['Acme', ''], usize: [0, 1, 2, 101, 1234] }

const lookup = (root, key) => key.split('.').reduce((value, part) => value?.[part], root)
const slot = name => `__AGENCY_WORD_${name}__`

export const rustLiteral = value => {
  assert.equal(typeof value, 'string', 'a wording is not text')
  assert(value.isWellFormed(), 'a wording holds a lone surrogate')
  // JSON escapes only quotes, backslashes and control characters; the first two mean the same in Rust.
  assert(!/[\u0000-\u001f\u007f]/u.test(value), 'a wording holds a control character')
  return JSON.stringify(value)
}

const filled = (source, parameters, values) =>
  parameters.reduce((text, [name], index) => text.replaceAll(slot(name), String(values[index])), source)

const sampleRows = parameters =>
  parameters.reduce((rows, [, type]) => rows.flatMap(row => samples[type].map(value => [...row, value])), [[]])

export const rustFormat = (fn, parameters, { except = () => false } = {}) => {
  const source = fn(...parameters.map(([name]) => slot(name)))
  for (const [name] of parameters) assert(source.includes(slot(name)), `the wording drops ${name}`)
  for (const values of sampleRows(parameters).filter(values => !except(values))) {
    assert.equal(filled(source, parameters, values), fn(...values), `the wording branches on ${values.join(', ')}`)
  }
  // Braces in the wording stay literal; only the slots become Rust format arguments.
  const escaped = source.replaceAll('{', '{{').replaceAll('}', '}}')
  const text = parameters.reduce((text, [name]) => text.replaceAll(slot(name), `{${name}}`), escaped)
  // A wording that is only its one value is that value as a `String`, not a format of it.
  const alone = parameters.find(([name]) => text === `{${name}}`)
  if (alone) return `${alone[0]}.${alone[1] === '&str' ? 'to_owned' : 'to_string'}()`
  return `format!(${rustLiteral(text)})`
}

const method = (name, args, type, arms) =>
  `    pub ${type === "&'static str" ? 'const ' : ''}fn ${name}(self${args}) -> ${type} {\n        match self {\n${arms.map((arm, index) => `            Self::${variants[index]} => ${arm},`).join('\n')}\n        }\n    }\n`

const wrap = methods => `${header}use crate::Words;\n\n#[rustfmt::skip]\nimpl Words {\n${methods.join('\n')}\n}\n`

const found = (inbox, key) => {
  const value = lookup(inbox, key)
  assert(value !== undefined, `the web has no wording ${key}`)
  return value
}

/** A count in the language's digits and grouping, as `fmt.integer` writes it (1,234). */
const integer = (locale, value) => new Intl.NumberFormat(locale).format(value)

/** Counts up to two may be words of their own ("this minute", "yesterday", 「一昨日」); every larger count is one sentence with the grouped number in it. */
const relativeArm = (locale, unit) => {
  const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  const say = count => format.format(-count, unit)
  const source = say(3)
  assert.equal(source.split('3').length, 2, `the ${unit} wording does not hold its number once`)
  const [before, after] = source.split('3')
  for (const count of [4, 47, 101, 1234, 123456]) {
    assert.equal(`${before}${integer(locale, count)}${after}`, say(count), `the ${unit} wording branches on ${count}`)
  }
  const sentence = `${before}{}${after}`.replaceAll('{', '{{').replaceAll('}', '}}').replace('{{}}', '{}')
  const words = [0, 1, 2].map(count => `${count} => ${rustLiteral(say(count))}.to_owned()`).join(', ')
  return `match count { ${words}, _ => format!(${rustLiteral(sentence)}, crate::integer(count)) }`
}

const countArm = fn => {
  const parameters = [['count', 'usize']]
  return `if count == 1 { ${rustLiteral(fn(1))}.to_owned() } else { ${rustFormat(fn, parameters, { except: ([count]) => count === 1 })} }`
}

/** A web function of a count and the count written in digits: one wording for one, and one for every other count. */
const shownArm = fn => {
  const [one, many] = [1, 2].map(count => shown => fn(count, shown))
  for (const count of [0, 2, 3, 101, 1234]) assert.equal(fn(count, slot('shown')), many(slot('shown')), `the wording branches on ${count}`)
  const parameters = [['shown', '&str']]
  if (one(slot('shown')) === many(slot('shown'))) return `{ let shown = crate::integer(count); ${rustFormat(many, parameters)} }`
  return `{ let shown = crate::integer(count); if count == 1 { ${rustFormat(one, parameters)} } else { ${rustFormat(many, parameters)} } }`
}

/** A web function of a count and a label: one wording with the label for one, and one with the count, and no label, for every other count. */
const labelledArm = fn => {
  const one = rustFormat(label => fn(1, label), [['label', '&str']])
  const many = count => fn(count, slot('label'))
  for (const count of [0, 2, 101, 1234]) assert(!many(count).includes(slot('label')), `the wording names the label for ${count}`)
  return `if count != 1 { ${rustFormat(many, [['count', 'usize']], { except: ([count]) => count === 1 })} } else { ${one} }`
}

/** `text` with each swap made: the web's word is there once, so that a changed web wording is looked at again. */
const swapped = (key, swaps, text) => swaps.reduce((text, [from, to]) => {
  assert.equal(text.split(from).length, 2, `the web's ${key} does not hold ${from} exactly once`)
  return text.replace(from, to)
}, text)

/** The methods the tables of one set of words say, for the English and Japanese wording given in that order. */
const wordsOf = (tables, inboxes) => {
  const statics = Object.entries(tables.labels).map(([name, key]) =>
    method(name, '', "&'static str", inboxes.map(inbox => rustLiteral(found(inbox, key)))))
  const swaps = Object.entries(tables.changed).map(([name, [key, swaps]]) =>
    method(name, '', "&'static str", inboxes.map((inbox, index) => rustLiteral(swapped(key, swaps[index], found(inbox, key))))))
  const keyedWords = Object.entries(tables.keyed).map(([name, [key, sendKey]]) =>
    method(name, '', "&'static str", inboxes.map(inbox => {
      const fn = found(inbox, key)
      assert.equal(typeof fn, 'function', `the web's ${key} is not a function of the key that sends`)
      return rustLiteral(fn(sendKey))
    })))
  const formats = Object.entries(tables.templates).map(([name, [key, ...parameters]]) =>
    method(name, parameters.map(([arg, type]) => `, ${arg}: ${type}`).join(''), 'String',
      inboxes.map(inbox => rustFormat(found(inbox, key), parameters))))
  const changedFormats = Object.entries(tables.changedTemplates ?? {}).map(([name, [key, swaps, ...parameters]]) =>
    method(name, parameters.map(([arg, type]) => `, ${arg}: ${type}`).join(''), 'String', inboxes.map((inbox, index) => {
      const fn = found(inbox, key)
      return rustFormat((...values) => swapped(key, swaps[index], fn(...values)), parameters)
    })))
  const plurals = Object.entries(tables.counts).map(([name, key]) =>
    method(name, ', count: usize', 'String', inboxes.map(inbox => countArm(found(inbox, key)))))
  const fixed = Object.entries(tables.fixed).map(([name, [key, first, ...parameters]]) =>
    method(name, parameters.map(([arg, type]) => `, ${arg}: ${type}`).join(''), 'String', inboxes.map(inbox => {
      const fn = found(inbox, key)
      return rustFormat((...values) => fn(first, ...values), parameters)
    })))
  const shown = Object.entries(tables.shown).map(([name, key]) =>
    method(name, ', count: usize', 'String', inboxes.map(inbox => shownArm(found(inbox, key)))))
  const labelled = Object.entries(tables.labelled ?? {}).map(([name, key]) =>
    method(name, ', count: usize, label: &str', 'String', inboxes.map(inbox => labelledArm(found(inbox, key)))))
  return { static: [...statics, ...swaps, ...keyedWords], formatted: [...formats, ...changedFormats, ...plurals, ...fixed, ...shown, ...labelled] }
}

/** The generated files, keyed by name, for the English and Japanese inbox wording given in that order. */
export const generate = inboxes => {
  assert.equal(inboxes.length, variants.length)
  const inbox = wordsOf({ labels, changed, keyed, templates, counts, fixed: {}, shown: {} }, inboxes)
  const talk = wordsOf({ labels: talkLabels, changed: talkChanged, keyed: {}, templates: talkTemplates, changedTemplates: talkChangedTemplates, counts: {}, fixed: talkFixed, shown: talkShown, labelled: talkLabelled }, inboxes)
  const times = Object.entries(relatives).map(([name, unit]) =>
    method(name, ', count: usize', 'String', locales.map(locale => relativeArm(locale, unit))))
  return {
    'labels.rs': wrap(inbox.static), 'templates.rs': wrap(inbox.formatted), 'relative.rs': wrap(times),
    'talk.rs': wrap([...talk.static, ...talk.formatted]),
  }
}

/** The names of the files whose content differs from what the web wording generates. */
export const stale = (expected, actual) => Object.keys(expected).filter(file => actual[file] !== expected[file])

// The web's files import each other without the extension, which a bundler resolves and Node does not: the
// extension is added where the name alone finds nothing, so that the web's own words are read from the web's own files.
registerHooks({
  resolve: (specifier, context, next) => {
    try { return next(specifier, context) } catch (error) {
      if (error.code === 'ERR_MODULE_NOT_FOUND' && specifier.startsWith('.')) return next(`${specifier}.ts`, context)
      throw error
    }
  },
})

export const readWeb = webRoot => Promise.all(locales.map(async locale => {
  const { inbox } = await import(new URL(`src/i18n/${locale}/inbox.ts`, webRoot))
  const { app, settings, time, nav } = await import(new URL(`src/i18n/${locale}/shell.ts`, webRoot))
  const { rootChanges } = await import(new URL(`src/i18n/${locale}/rootChanges.ts`, webRoot))
  const { desk } = await import(new URL(`src/i18n/${locale}/desk.ts`, webRoot))
  const { talk: webTalk } = await import(new URL(`src/i18n/${locale}/talk.ts`, webRoot))
  const { talkNative } = await import(new URL(`src/i18n/${locale}/talkNative.ts`, webRoot))
  const talk = { ...webTalk, ...talkNative, head: { ...webTalk.head, ...talkNative.head } }
  const { talkRefusal } = await import(new URL(`src/i18n/${locale}/talkRefusal.ts`, webRoot))
  const { notices } = await import(new URL(`src/i18n/${locale}/notices.ts`, webRoot))
  return { ...inbox, app, settings, time, nav, rootChanges, desk, talk, talkRefusal, notices }
}))

const webRoot = new URL('../../web/', import.meta.url)
const crateSource = new URL('../crates/desktop-words/src/', import.meta.url)

export const readCrate = async files =>
  Object.fromEntries(await Promise.all(files.map(async file => [file, await readFile(new URL(file, crateSource), 'utf8')])))

const main = async () => {
  const expected = generate(await readWeb(webRoot))
  if (process.argv.includes('--write')) {
    await Promise.all(Object.entries(expected).map(([file, content]) => writeFile(new URL(file, crateSource), content)))
    return
  }
  const differing = stale(expected, await readCrate(Object.keys(expected)))
  if (differing.length > 0) {
    console.error(`${differing.join(', ')} differ from the web wording: review it, then run node tools/inbox-words.mjs --write`)
    process.exit(1)
  }
  console.log('Desktop inbox words match the English and Japanese web sources.')
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) await main()
