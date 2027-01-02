// What a push notification says and where it leads, as plain functions that use nothing of the worker. The service
// worker (sw.js) loads this file and only calls it, so that what decides is tested (src/app/pwa/pushWorker.test.ts).
// The payload is the node's notice, as the iPhone's is: `{ agency: { type?, org?, team?, request?, id? }, badge?, title?,
// label?, detail? }`. A request has `label` (the team's) and `detail` (its title), which go in the body after a title of
// its own, so that no text a team's node wrote is ever the title; a device or a refused decision (`code` beside its `id` when it may have taken effect) has a
// `detail` (the device's label, the decision's title). Text is there only when the node allows it (`hideTitles` leaves it
// out); without it the notification says only what kind it is, and nothing is added to it. A recovery of an org that was
// started (`type: "recovery"`, `org`, and `startedAt`, `finishesAt` when the node gives them) and a held root change (`type:
// "root"`, `org`, `id`, `waiting`) are worded here, in the viewer's language, and lead to the desk. An agent's reply (`type: "reply"`,
// `org`, `team`, `talkWith`, and the agent's label as `detail` when the node allows it) is worded here too and leads to its conversation:
// the payload never carries the reply's text, and nothing here reads one. A version of an agent's unit key (`unit`), a change signed on a device's approval (`approved`) and a kind that is not known here show the node's own `title` and `body`. A broken rule (`type: "rule"`, `org`, `unit`, `plugin`, and the unit's label as `detail`
// when the node allows it) is worded here and leads to the unit's page, whose panels say which rule: the payload never names the rule.
;(function (scope) {
  /** A plain identifier: letters, digits, `.`, `_`, `-`. Anything else is never used to make an address or a tag. */
  const PLAIN = /^[A-Za-z0-9._-]{1,200}$/
  const isPlain = (value) => typeof value === 'string' && PLAIN.test(value) && value !== '.' && value !== '..'

  const TITLE_CHARS = 120
  const BODY_CHARS = 240

  // The words of the iPhone's alerts (apple/Shared/*.lproj/Localizable.strings) and of the page's own notices, so that one event
  // reads the same on every surface; src/app/pwa/pushWorker.test.ts compares them with the iPhone's file.
  const WORDS = {
    en: {
      app: 'Agency',
      request: 'A request is waiting for you',
      requestTitle: 'A request for you',
      requestBody: (label, title) => quoted(label, title, '\u201c', '\u201d'),
      device: (label) => (label === undefined ? 'A device is waiting to be added' : 'Device \u201c' + label + '\u201d is waiting to be added'),
      decision: (title) => (title === undefined ? 'A decision was refused' : 'The decision on \u201c' + title + '\u201d was refused'),
      decisionUnknown: (title) => (title === undefined ? 'Not known if a decision took effect' : 'Not known if the decision \u201c' + title + '\u201d took effect'),
      reply: (label) => (label === undefined ? 'An AI agent replied' : 'AI agent \u201c' + label + '\u201d replied'),
      recovery: (org, at) =>
        (org === undefined ? 'A recovery of an org was started' : 'A recovery of ' + org + ' was started') + (at.started ? ' at ' + at.started : '') + '. ' + (at.finishes ? 'It takes effect at ' + at.finishes + '. ' : '') + 'Open the desk to see it.',
      teamNode: (name, teams, isBack) => 'The node of team ' + name + (teams > 1 ? ' (' + teams + ' teams in all)' : '') + (isBack ? ' answers again' : ' has not answered for 24 hours'),
      root: (org, n) => (n > 1 ? n + ' changes' : 'A change') + (org === undefined ? '' : ' to ' + org) + (n > 1 ? ' wait' : ' waits') + ' for the root key\u2019s signature. Open the desk to see ' + (n > 1 ? 'them' : 'it') + '.',
      rule: (label) => (label === undefined ? 'A unit is not keeping a rule' : label + ' is not keeping a rule'),
    },
    ja: {
      app: 'Agency',
      request: 'あなたを待っているリクエストがあります',
      requestTitle: 'あなた宛てのリクエスト',
      requestBody: (label, title) => quoted(label, title, '\u300c', '\u300d'),
      device: (label) => (label === undefined ? 'ブラウザやアプリが登録を待っています' : 'ブラウザやアプリ\u300c' + label + '\u300d\u304c登録を待っています'),
      decision: (title) => (title === undefined ? '決定が断られました' : '\u300c' + title + '\u300d\u306e決定は断られました'),
      decisionUnknown: (title) => (title === undefined ? '反映されたか分からない決定があります' : '\u300c' + title + '\u300d\u306e決定は、反映されたか分かりません'),
      reply: (label) => (label === undefined ? 'エージェントが返信しました' : 'エージェント\u300c' + label + '\u300dが返信しました'),
      recovery: (org, at) =>
        (org === undefined ? '組織の鍵の復旧が始まりました' : org + ' の組織の鍵の復旧が始まりました') + (at.started ? '（' + at.started + '）' : '') + '。' + (at.finishes ? at.finishes + ' に有効になります。' : '') + 'インボックスで確認してください。',
      teamNode: (name, teams, isBack) => 'チーム ' + name + ' のノード' + (teams > 1 ? '（計 ' + teams + ' チーム）' : '') + (isBack ? 'がまた応答しています' : 'が 24 時間応答していません'),
      root: (org, n) => (org === undefined ? '' : org + ' の') + '変更' + (n > 1 ? ' ' + n + ' 件が' : 'が') + '、組織の鍵の署名を待っています。インボックスで確認してください。',
      rule: (label) => (label === undefined ? '決まりを守れていないチームがあります' : label + ' が決まりを守れていません'),
    },
  }

  // A character that reorders or hides how a line reads becomes `?`, as the node and the page print it (src/shared/printable.ts; the set is
  // testdata/label-hidden-chars.json, and a test holds this copy to it). The three subdivision flags (England, Scotland, Wales) stay whole and every other tag character is hidden.
  const HIDDEN = new RegExp('(\\u{1F3F4}(?:\\u{E0067}\\u{E0062}\\u{E0065}\\u{E006E}\\u{E0067}|\\u{E0067}\\u{E0062}\\u{E0073}\\u{E0063}\\u{E0074}|\\u{E0067}\\u{E0062}\\u{E0077}\\u{E006C}\\u{E0073})\\u{E007F})|[' + String.raw`\u0000-\u001F\u007F-\u009F\u00AD\u061C\u180E\u200B\u200E\u200F\u2028-\u202E\u2060-\u206F\uFEFF\uFFF9-\uFFFB\u{E0001}\u{E0020}-\u{E007F}` + ']', 'gu')
  // The mark comes first, then the trim: `trim` takes U+FEFF and the control whitespace off, and the page would have said a mark there.
  /** At most `length` characters, counted as the reader sees them (code points), so that no emoji is cut in two. */
  const cut = (value, length) => {
    const text = typeof value === 'string' ? value.replace(HIDDEN, (_all, kept) => kept ?? '?').trim() : ''
    return text === '' ? undefined : Array.from(text).slice(0, length).join('')
  }

  /** `<label>: <open><title><close>` in at most BODY_CHARS characters: the title is cut inside its quotes, ending with `…`, so the closing quote stays. */
  const quoted = (label, title, open, close) => {
    const room = BODY_CHARS - Array.from(label + ': ' + open + close).length
    const chars = Array.from(title)
    const inner = chars.length <= room ? title : chars.slice(0, Math.max(room - 1, 0)).join('') + '\u2026'
    return label + ': ' + open + inner + close
  }

  /** A time as the viewer reads one (their locale and zone), or nothing when it is not a time. */
  function timeOf(value, language) {
    // Only a time of the node's own shape (RFC 3339): `Date.parse` takes many words and numbers for a date, such as '12' or 'Mar 3'.
    const ms = typeof value === 'string' && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})$/.test(value) ? Date.parse(value) : NaN
    if (Number.isNaN(ms)) return undefined
    try {
      return new Intl.DateTimeFormat(language, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(new Date(ms))
    } catch {
      return undefined
    }
  }

  /** The payload as an object, or nothing when it is not one. */
  function parse(data) {
    let value = data
    if (typeof data === 'string') {
      try {
        value = JSON.parse(data)
      } catch {
        return undefined
      }
    }
    return typeof value === 'object' && value !== null && !Array.isArray(value) ? value : undefined
  }

  /** `request` unless the payload says `device`, `decision`, `recovery`, `root`, `reply`, `teamNode`, `unit`, `rule` or `approved`; `other` for a type it does not know. */
  function kindOf(payload) {
    const agency = payload.agency
    if (typeof agency !== 'object' || agency === null) return undefined
    if (agency.type === undefined) return 'request'
    const known = ['device', 'decision', 'recovery', 'root', 'reply', 'teamNode', 'unit', 'rule', 'approved']
    return known.includes(agency.type) ? agency.type : 'other'
  }

  /** Whether it is about a decision of which nobody can know if it took effect: it is then not told as refused. */
  const mayHaveTakenEffect = (kind, agency) => kind === 'decision' && agency.code === 'envelopeCutShort'

  /**
   * Names what the notice is about, so that a browser replaces one notification with another about the same thing
   * (the page's own and this one, for one event): `request/<org>/<team>/<id>`, `decision/<id>`, `device`. The same
   * strings the page uses (src/features/notices/model/present.ts), `recovery/<org>`, and `reply/<org>/<team>/<talkWith>`. No tag when an identifier is not a plain one.
   */
  function tagOf(payload) {
    const agency = payload.agency
    switch (kindOf(payload)) {
      case 'device':
        return 'device'
      case 'decision':
        return isPlain(agency.id) ? 'decision/' + agency.id : undefined
      case 'recovery':
        return isPlain(agency.org) ? 'recovery/' + agency.org : undefined
      case 'root':
        return isPlain(agency.id) ? 'root/' + agency.id : undefined
      case 'reply':
        return isPlain(agency.org) && isPlain(agency.team) && isPlain(agency.talkWith) ? 'reply/' + agency.org + '/' + agency.team + '/' + agency.talkWith : undefined
      case 'teamNode':
        return isPlain(agency.org) && isPlain(agency.team) ? 'team-node/' + agency.org + '/' + agency.team : undefined
      case 'unit':
        return isPlain(agency.org) && isPlain(agency.unit) ? 'unit/' + agency.org + '/' + agency.unit + (agency.isRemoval === true ? '/remove' : '/change') : undefined
      case 'approved':
        return isPlain(agency.id) && Number.isInteger(agency.version) ? 'approved/' + agency.id + '/' + agency.version : undefined
      case 'rule':
        return isPlain(agency.org) && isPlain(agency.unit) && isPlain(agency.plugin) ? 'rule/' + agency.org + '/' + agency.unit + '/' + agency.plugin : undefined
      case 'request':
        return isPlain(agency.org) && isPlain(agency.team) && isPlain(agency.request) ? 'request/' + agency.org + '/' + agency.team + '/' + agency.request : undefined
      default:
        return undefined
    }
  }

  /**
   * Where a tap goes: the request on the desk (`item` is `<org>:<team>:<request>`), the devices screen, or the desk. An
   * address is made only of plain identifiers; anything else, a kind that is not known, and a payload with no `agency`
   * lead to the desk.
   */
  function targetOf(payload) {
    const kind = kindOf(payload)
    if (kind === 'device') return '/devices'
    const agency = payload.agency
    // A reply opens its conversation, by the target the node names the agent by; without a plain one the Talk list.
    if (kind === 'reply') return isPlain(agency.org) && isPlain(agency.team) && isPlain(agency.talkWith) ? '/talk/' + encodeURIComponent(agency.org) + '/' + encodeURIComponent(agency.team) + '/' + encodeURIComponent(agency.talkWith) : '/talk'
    // A broken rule opens its unit's page, whose plugin panels say which rule broke.
    if (kind === 'rule') return isPlain(agency.org) && isPlain(agency.unit) ? '/org/' + encodeURIComponent(agency.org) + '/' + encodeURIComponent(agency.unit) : '/desk'
    // A decision that may have taken effect opens its own card, which has the reason and the way to decide again.
    if (mayHaveTakenEffect(kind, agency) && isPlain(agency.id)) return '/desk?item=' + encodeURIComponent('decided:' + agency.id)
    if (kind === 'request' && isPlain(agency.org) && isPlain(agency.team) && isPlain(agency.request)) {
      return '/desk?item=' + encodeURIComponent(agency.org + ':' + agency.team + ':' + agency.request)
    }
    return '/desk'
  }

  /**
   * What to show: the node's title and body when it sent them, else the wording of the kind in the viewer's
   * language. A payload that is not one gives a plain "Agency" notification that opens the desk. Never `renotify`:
   * when a notification replaces another about the same thing, it does so quietly.
   */
  function contentOf(data, language) {
    const words = WORDS[typeof language === 'string' && language.toLowerCase().startsWith('ja') ? 'ja' : 'en']
    const payload = parse(data)
    const kind = payload === undefined ? undefined : kindOf(payload)
    if (payload === undefined || kind === undefined) return { title: words.app, body: '', tag: undefined, url: '/desk' }
    const tag = tagOf(payload)
    const url = targetOf(payload)
    if (kind === 'request') {
      const label = cut(payload.label, TITLE_CHARS)
      const detail = cut(payload.detail, BODY_CHARS)
      if (label === undefined || detail === undefined) return { title: words.app, body: words.request, tag, url }
      return { title: words.requestTitle, body: words.requestBody(label, detail), tag, url }
    }
    // A recovery and a held root change are worded here, in the viewer's language: the node's English names a time in its own way
    // and a label, and the desk (where a tap leads) says the rest. A recovery says its times in the viewer's locale and zone.
    const org = isPlain(payload.agency.org) ? payload.agency.org : undefined
    if (kind === 'recovery') {
      const at = { started: timeOf(payload.agency.startedAt, language), finishes: timeOf(payload.agency.finishesAt, language) }
      return { title: words.app, body: words.recovery(org, at), tag, url }
    }
    if (kind === 'root') return { title: words.app, body: words.root(org, payload.agency.waiting >= 2 && payload.agency.waiting <= 9999 && Number.isInteger(payload.agency.waiting) ? payload.agency.waiting : 1), tag, url }
    // A team's node that is gone or back (`type: "teamNode"`, `org`, `team`, `teams` and `state` `gone` or `back`, and the team's label as
    // `detail` when the node allows it) names the first team by its label, else by its ids, and says how many teams wait on the node.
    if (kind === 'teamNode') {
      const ids = isPlain(payload.agency.org) && isPlain(payload.agency.team) ? payload.agency.org + '/' + payload.agency.team : undefined
      const name = cut(payload.detail, BODY_CHARS) ?? ids
      const teams = Number.isInteger(payload.agency.teams) && payload.agency.teams >= 2 && payload.agency.teams <= 9999 ? payload.agency.teams : 1
      return name === undefined ? { title: words.app, body: '', tag, url } : { title: words.app, body: words.teamNode(name, teams, payload.agency.state === 'back'), tag, url }
    }
    // A broken rule's tag is of its plugin (`tagOf`), as the node's collapse id is: two rules of one plugin say the same, so one replaces the other.
    if (kind === 'rule') return { title: words.app, body: words.rule(cut(payload.detail, BODY_CHARS)), tag, url }
    if (kind === 'unit' || kind === 'approved' || kind === 'other') {
      const title = cut(payload.title, TITLE_CHARS)
      const body = cut(payload.body, BODY_CHARS)
      return title === undefined || body === undefined ? { title: words.app, body: '', tag, url } : { title, body, tag, url }
    }
    // The agent's label arrives as `detail` and is left out when the node hides titles. A reply's text is never in a payload, and is never read here.
    const said = mayHaveTakenEffect(kind, payload.agency) ? words.decisionUnknown : words[kind]
    return { title: words.app, body: said(cut(payload.detail, BODY_CHARS)), tag, url }
  }

  /** Whether to show it: not while a window of the app is in front, where the page itself tells what is new. */
  function shouldShow(windows) {
    return !windows.some((one) => one.focused === true && one.visibilityState !== 'hidden')
  }

  /** The window to bring forward on a tap: one of the app (same origin) if there is any, else a new one is opened. */
  function windowToFocus(windows) {
    return windows.find((one) => one.focused === true) || windows[0]
  }

  scope.AgencyNotice = { isPlain, parse, kindOf, tagOf, targetOf, contentOf, shouldShow, windowToFocus }
})(typeof self === 'undefined' ? globalThis : self)
