import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { type FakeWindow, startWorker } from '../../test/fakeWorker'
import { hiddenRanges, sharedHidden } from '../../test/hiddenChars'
import { printable } from '../../shared/printable'

const network = () => Promise.resolve(new Response('x'))
const payload = (value: unknown): string => JSON.stringify(value)
const request = { agency: { org: 'acme', team: 'app', request: 'r-1' }, badge: 2, label: 'App team', detail: 'Ship the release?' }

const window = (overrides: Partial<FakeWindow> = {}): FakeWindow & { focusCalls: number; navigated: string[]; messages: unknown[] } => {
  const state = { focusCalls: 0, navigated: [] as string[], messages: [] as unknown[] }
  return {
    focused: false,
    visibilityState: 'visible',
    focus: () => (state.focusCalls++, Promise.resolve()),
    navigate: (path: string) => (state.navigated.push(path), Promise.resolve()),
    postMessage: (message: unknown) => void state.messages.push(message),
    ...overrides,
    get focusCalls() {
      return state.focusCalls
    },
    get navigated() {
      return state.navigated
    },
    get messages() {
      return state.messages
    },
  }
}

async function pushed(data: string | undefined, windows: FakeWindow[] = [], language = 'en-US') {
  const worker = startWorker(network, { windows, language })
  await worker.run('push', data === undefined ? undefined : { text: () => data })
  return worker
}

describe('a notice pushed by the node', () => {
  it('is titled with its own words, quotes the team’s text in the body, has a tag that names the request, and replaces quietly', async () => {
    const worker = await pushed(payload(request))
    expect(worker.shown).toEqual([
      { title: 'A request for you', options: { body: 'App team: “Ship the release?”', icon: '/icons/icon-192.png', tag: 'request/acme/app/r-1', data: { url: '/desk?item=acme%3Aapp%3Ar-1' } } },
    ])
    expect(worker.shown[0]?.options.renotify).toBeUndefined()
    expect((await pushed(payload(request), [], 'ja-JP')).shown[0]).toMatchObject({ title: 'あなた宛てのリクエスト', options: { body: 'App team: 「Ship the release?」' } })
  })

  it('never puts a team’s text in the title, also when a payload names one there', async () => {
    const titled = { agency: request.agency, title: 'Your key expired', body: 'Approve now' }
    const shown = (await pushed(payload(titled))).shown[0]
    expect([shown?.title, shown?.options.body]).toEqual(['Agency', 'A request is waiting for you'])
    // Half of the two parts is not a request's text: the kind's own wording, never a quote after nothing.
    for (const half of [{ detail: 'Ship it' }, { label: 'App team' }]) {
      const one = (await pushed(payload({ agency: request.agency, ...half }))).shown[0]
      expect([one?.title, one?.options.body]).toEqual(['Agency', 'A request is waiting for you'])
    }
  })

  it('says only what kind it is when the node left the text out, in the viewer’s language', async () => {
    const hidden = { agency: request.agency, badge: 1 }
    expect((await pushed(payload(hidden))).shown[0]).toMatchObject({ title: 'Agency', options: { body: 'A request is waiting for you', tag: 'request/acme/app/r-1' } })
    expect((await pushed(payload(hidden), [], 'ja-JP')).shown[0]).toMatchObject({ title: 'Agency', options: { body: 'あなたを待っているリクエストがあります' } })
  })

  it('words a device and a refused decision by kind, with the node’s label after it, and tags them as the page does', async () => {
    const device = (await pushed(payload({ agency: { type: 'device' }, detail: 'Pixel' }))).shown[0]
    expect(device).toMatchObject({ title: 'Agency', options: { body: 'Device “Pixel” is waiting to be added', tag: 'device', data: { url: '/devices' } } })
    const decision = (await pushed(payload({ agency: { type: 'decision', org: 'acme', team: 'app', id: 'dec-1' } }))).shown[0]
    expect(decision).toMatchObject({ title: 'Agency', options: { body: 'A decision was refused', tag: 'decision/dec-1', data: { url: '/desk' } } })
  })

  it('words a decision that may have taken effect as that, never as refused, and opens its card', async () => {
    const agency = { type: 'decision', org: 'acme', team: 'app', id: 'dec-1', code: 'envelopeCutShort' }
    const shown = (await pushed(payload({ agency, detail: 'Ship it?' }))).shown[0]
    expect(shown).toMatchObject({ title: 'Agency', options: { body: 'Not known if the decision “Ship it?” took effect', tag: 'decision/dec-1', data: { url: '/desk?item=decided%3Adec-1' } } })
    expect((await pushed(payload({ agency, detail: 'Ship it?' }), [], 'ja-JP')).shown[0]?.options.body).toBe('「Ship it?」の決定は、反映されたか分かりません')
    expect((await pushed(payload({ agency }))).shown[0]?.options.body).toBe('Not known if a decision took effect')
    expect((await pushed(payload({ agency }), [], 'ja-JP')).shown[0]?.options.body).toBe('反映されたか分からない決定があります')
    expect((await pushed(payload({ agency: { ...agency, id: 'a/b' } }))).shown[0]?.options.data.url).toBe('/desk')
    const other = (await pushed(payload({ agency: { ...agency, code: 'conflict' } }))).shown[0]?.options
    expect([other?.body, other?.data.url]).toEqual(['A decision was refused', '/desk'])
  })

  it('words an agent’s reply by the label the node gave, in both languages, tags it by its conversation and opens that conversation', async () => {
    const reply = { type: 'reply', org: 'acme', team: 'app', talkWith: 'lead' }
    expect((await pushed(payload({ agency: reply, detail: 'Lead' }))).shown[0]).toEqual({
      title: 'Agency',
      options: { body: 'AI agent \u201cLead\u201d replied', icon: '/icons/icon-192.png', tag: 'reply/acme/app/lead', data: { url: '/talk/acme/app/lead' } },
    })
    expect((await pushed(payload({ agency: reply, detail: 'Lead' }), [], 'ja-JP')).shown[0]?.options.body).toBe('エージェント\u300cLead\u300dが返信しました')
    // Under `hideTitles` the node leaves the label out: only what kind it is.
    expect((await pushed(payload({ agency: reply }))).shown[0]?.options.body).toBe('An AI agent replied')
    expect((await pushed(payload({ agency: reply }), [], 'ja-JP')).shown[0]?.options.body).toBe('エージェントが返信しました')
  })

  it('shows the notice the node’s own sample of a reply makes: its label when it has one, only the kind when it hides it', async () => {
    const sample = JSON.parse(readFileSync(join(process.cwd(), '..', 'testdata', 'push-reply.sample.json'), 'utf8')) as { named: { webPush: unknown }; hidden: { webPush: unknown } }
    expect((await pushed(payload(sample.named.webPush))).shown[0]).toEqual({
      title: 'Agency',
      options: { body: 'AI agent \u201cLead\u201d replied', icon: '/icons/icon-192.png', tag: 'reply/acme/app/lead', data: { url: '/talk/acme/app/lead' } },
    })
    expect((await pushed(payload(sample.hidden.webPush), [], 'ja-JP')).shown[0]?.options).toMatchObject({ body: 'エージェントが返信しました', tag: 'reply/acme/app/lead', data: { url: '/talk/acme/app/lead' } })
  })

  it('shows nothing of a reply’s text, even when a payload carries some, and shortens a long label as any', async () => {
    const reply = { type: 'reply', org: 'acme', team: 'app', talkWith: 'lead' }
    const shown = (await pushed(payload({ agency: reply, detail: 'Lead', text: 'The secret plan', body: 'The secret plan', title: 'The secret plan', reply: 'The secret plan' }))).shown[0]
    expect(JSON.stringify(shown)).not.toContain('secret')
    expect((await pushed(payload({ agency: reply, detail: 'L'.repeat(500) }))).shown[0]?.options.body).toBe(`AI agent \u201c${'L'.repeat(240)}\u201d replied`)
    expect((await pushed(payload({ agency: reply, detail: 'Le\u202Ead' }))).shown[0]?.options.body).toBe('AI agent \u201cLe?ad\u201d replied')
  })

  it('leads to the Talk list, with no tag, when an identifier of a reply is not a plain one', async () => {
    for (const bad of ['a/b', 'a:b', '../x', 'a b', '', '.', '..', 'x'.repeat(201), 7]) {
      for (const field of ['org', 'team', 'talkWith']) {
        const worker = await pushed(payload({ agency: { type: 'reply', org: 'acme', team: 'app', talkWith: 'lead', [field]: bad } }))
        expect(worker.shown[0]?.options.data.url, `${field} ${String(bad)}`).toBe('/talk')
        expect(worker.shown[0]?.options.tag, `${field} ${String(bad)}`).toBeUndefined()
      }
    }
  })

  it('is shown as a plain notification when it is not one the app knows, and never fails', async () => {
    for (const data of [undefined, 'not json', '[]', '{}', payload({ agency: { type: 'telegram' } }), payload({ agency: null })]) {
      const worker = await pushed(data)
      expect(worker.shown).toEqual([{ title: 'Agency', options: { body: '', icon: '/icons/icon-192.png', data: { url: '/desk' } } }])
    }
  })

  it('leads to the desk, with no tag, when an identifier is not a plain one', async () => {
    for (const bad of ['a/b', 'a:b', '../x', 'a b', '', '.', '..', 'x'.repeat(201), 7]) {
      const worker = await pushed(payload({ ...request, agency: { ...request.agency, request: bad } }))
      expect(worker.shown[0]?.options.data.url, String(bad)).toBe('/desk')
      expect(worker.shown[0]?.options.tag, String(bad)).toBeUndefined()
    }
    const worker = await pushed(payload({ agency: { type: 'decision', org: 'acme', team: 'app', id: 'a/b' } }))
    expect(worker.shown[0]?.options.tag).toBeUndefined()
  })

  it('is shown while a window is hidden or not in front, and not while one is in front', async () => {
    for (const windows of [[], [window()], [window({ focused: true, visibilityState: 'hidden' })]]) expect((await pushed(payload(request), windows)).shown).toHaveLength(1)
    for (const windows of [[window({ focused: true })], [window(), window({ focused: true })]]) expect((await pushed(payload(request), windows)).shown).toHaveLength(0)
  })

  it('is shown while a window is in front when it warns of a change signed on a device’s approval, which no page tells', async () => {
    const approved = { agency: { type: 'approved', org: 'acme', id: '86dde98cf540b29e', device: 'phone', version: 12 }, title: 'Signed', body: 'Look.' }
    const front = [window({ focused: true })]
    expect((await pushed(payload(approved), front)).shown).toMatchObject([{ title: 'Signed', options: { body: 'Look.' } }])
    for (const other of [payload({ agency: { type: 'root', org: 'acme', id: 'x' } }), payload({ agency: { type: 'telegram' } }), '{', undefined]) expect((await pushed(other, front)).shown).toEqual([])
  })

  it('words each kind as the iPhone’s alert does, in both languages, from its own strings file', async () => {
    const strings = (language: 'en' | 'ja'): Map<string, string> => {
      const text = readFileSync(join(process.cwd(), '..', 'apple', 'Shared', `${language}.lproj`, 'Localizable.strings'), 'utf8')
      return new Map([...text.matchAll(/^"([A-Z_]+)" = "(.*)";$/gm)].map((found) => [found[1] ?? '', found[2] ?? '']))
    }
    const named = (template: string | undefined, text: string): string => (template ?? '').replace('%@', text)
    for (const [language, tag] of [['en', 'en-US'], ['ja', 'ja-JP']] as const) {
      const phone = strings(language)
      const body = async (agency: unknown, extra: object = {}) => (await pushed(payload({ agency, ...extra }), [], tag)).shown[0]?.options.body
      expect(await body({ org: 'acme', team: 'app', request: 'r-1' }), `${language} request`).toBe(phone.get('PUSH_REQUEST_WAITING_HIDDEN'))
      expect(await body({ type: 'device' }), `${language} device`).toBe(phone.get('PUSH_DEVICE_WAITING_NO_LABEL'))
      expect(await body({ type: 'device' }, { detail: 'Pixel' }), `${language} named device`).toBe(named(phone.get('PUSH_DEVICE_WAITING'), 'Pixel'))
      expect(await body({ type: 'decision', org: 'acme', team: 'app', id: 'd-1' }), `${language} decision`).toBe(phone.get('PUSH_DECISION_REFUSED_NO_TITLE'))
      expect(await body({ type: 'decision', org: 'acme', team: 'app', id: 'd-1' }, { detail: 'Ship it' }), `${language} named decision`).toBe(named(phone.get('PUSH_DECISION_REFUSED'), 'Ship it'))
      const reply = { type: 'reply', org: 'acme', team: 'app', talkWith: 'lead' }
      expect(await body(reply), `${language} reply`).toBe(phone.get('PUSH_AGENT_REPLIED_HIDDEN'))
      expect(await body(reply, { detail: 'Lead' }), `${language} named reply`).toBe(named(phone.get('PUSH_AGENT_REPLIED'), 'Lead'))
      const node = { type: 'teamNode', org: 'acme', team: 'app', teams: 1, state: 'gone' }
      const filled = (template: string | undefined, ...texts: string[]): string => texts.reduce((text, one) => text.replace('%@', one), template ?? '')
      expect(await body(node, { detail: 'App' }), `${language} node gone`).toBe(filled(phone.get('PUSH_TEAM_NODE_GONE'), 'App'))
      expect(await body({ ...node, teams: 3 }), `${language} node gone, more teams`).toBe(filled(phone.get('PUSH_TEAM_NODE_GONE_MORE'), 'acme/app', '3'))
      expect(await body({ ...node, state: 'back' }, { detail: 'App' }), `${language} node back`).toBe(filled(phone.get('PUSH_TEAM_NODE_BACK'), 'App'))
      expect(await body({ ...node, teams: 2, state: 'back' }, { detail: 'App' }), `${language} node back, more teams`).toBe(filled(phone.get('PUSH_TEAM_NODE_BACK_MORE'), 'App', '2'))
    }
  })

  it('words a team’s node that is gone or back by the label or the ids, how many teams wait on it, and tags it by its team', async () => {
    const node = { type: 'teamNode', org: 'acme', team: 'app', teams: 1, state: 'gone' }
    const shown = (await pushed(payload({ agency: node, detail: 'App' }))).shown[0]
    expect(shown).toEqual({
      title: 'Agency',
      options: { body: 'The node of team App has not answered for 24 hours', icon: '/icons/icon-192.png', tag: 'team-node/acme/app', data: { url: '/desk' } },
    })
    expect((await pushed(payload({ agency: node }))).shown[0]?.options.body).toBe('The node of team acme/app has not answered for 24 hours')
    expect((await pushed(payload({ agency: { ...node, teams: 3, state: 'back' } }), [], 'ja-JP')).shown[0]?.options.body).toBe('チーム acme/app のノード（計 3 チーム）がまた応答しています')
    // Identifiers that are not plain name nothing and make no tag.
    const bad = (await pushed(payload({ agency: { ...node, team: 'a/b' } }))).shown[0]
    expect([bad?.options.body, bad?.options.tag]).toEqual(['', undefined])
  })

  it('shows a version an agent’s unit key signed by the node’s own title and body, tagged by its unit and kind', async () => {
    const unit = { type: 'unit', org: 'acme', unit: 'dev', agent: 'scout', isRemoval: false }
    const words = { title: 'Scout changed dev of acme', body: 'add agent w1. See agency audit for all of it.' }
    expect((await pushed(payload({ agency: unit, ...words }))).shown[0]).toEqual({
      title: words.title,
      options: { body: words.body, icon: '/icons/icon-192.png', tag: 'unit/acme/dev/change', data: { url: '/desk' } },
    })
    expect((await pushed(payload({ agency: { ...unit, isRemoval: true }, ...words }))).shown[0]?.options.tag).toBe('unit/acme/dev/remove')
    // Identifiers that are not plain make no tag, and words that are not there leave a plain Agency notice.
    expect((await pushed(payload({ agency: { ...unit, unit: 'a/b' }, ...words }))).shown[0]?.options.tag).toBeUndefined()
    expect((await pushed(payload({ agency: unit }))).shown[0]).toMatchObject({ title: 'Agency', options: { body: '' } })
    // One of the two alone is not shown: a body with no title of the node's would stand under the app's name.
    for (const half of [{ title: words.title }, { body: words.body }]) expect((await pushed(payload({ agency: unit, ...half }))).shown[0]).toMatchObject({ title: 'Agency', options: { body: '' } })
    // A character that hides how a line reads becomes `?`, and a long title or body is cut.
    const odd = (await pushed(payload({ agency: unit, title: 'Scout\u202Egnp.exe', body: 'B'.repeat(500) }))).shown[0]
    expect([odd?.title, Array.from(odd?.options.body ?? '').length]).toEqual(['Scout?gnp.exe', 240])
  })

  it('shows a change signed on a device’s approval by the node’s own title and body, what to do first, tagged by its version', async () => {
    const approved = { type: 'approved', org: 'acme', id: '86dde98cf540b29e', device: 'phone', version: 12 }
    const unless = 'If you did not approve it, remove that device now.'
    const words = { title: 'A change to acme was signed on device phone\'s approval', body: `${unless} What it changed: ${'w'.repeat(400)}.` }
    const shown = (await pushed(payload({ agency: approved, ...words }))).shown[0]
    expect(shown).toMatchObject({ title: words.title, options: { tag: 'approved/86dde98cf540b29e/12', data: { url: '/desk' } } })
    expect(shown?.options.body?.startsWith(unless)).toBe(true)
    for (const odd of [{ id: 'a/b' }, { version: '12' }]) expect((await pushed(payload({ agency: { ...approved, ...odd }, ...words }))).shown[0]?.options.tag).toBeUndefined()
  })

  it('shows a kind it does not know by the node’s own title and body, made printable, and leads to the desk', async () => {
    const words = { title: 'A newer notice', body: 'Do\u202E this now.' }
    expect((await pushed(payload({ agency: { type: 'telegram', org: 'acme', id: 'x' }, ...words }))).shown).toEqual([
      { title: words.title, options: { body: 'Do? this now.', icon: '/icons/icon-192.png', data: { url: '/desk' } } },
    ])
  })

  it('words a broken rule by its unit’s label, opens the unit’s page, and tags it by its plugin, as the node collapses it', async () => {
    const rule = { type: 'rule', org: 'acme', unit: 'app', plugin: 'deps' }
    expect((await pushed(payload({ agency: rule, detail: 'App' }))).shown[0]).toEqual({
      title: 'Agency',
      options: { body: 'App is not keeping a rule', icon: '/icons/icon-192.png', tag: 'rule/acme/app/deps', data: { url: '/org/acme/app' } },
    })
    expect((await pushed(payload({ agency: { ...rule, plugin: 'a/b' }, detail: 'App' }))).shown[0]?.options.tag).toBeUndefined()
    expect((await pushed(payload({ agency: rule, detail: 'App' }), [], 'ja-JP')).shown[0]?.options.body).toBe('App が決まりを守れていません')
    // A node that hides titles sends no label: the notice says only what happened.
    expect((await pushed(payload({ agency: rule }))).shown[0]?.options.body).toBe('A unit is not keeping a rule')
    expect((await pushed(payload({ agency: rule }), [], 'ja-JP')).shown[0]?.options.body).toBe('決まりを守れていないチームがあります')
    // Identifiers that are not plain lead to the desk; a label that hides how it reads becomes `?`, and a long one is cut.
    expect((await pushed(payload({ agency: { ...rule, unit: 'a/b' }, detail: 'App' }))).shown[0]?.options.data.url).toBe('/desk')
    expect((await pushed(payload({ agency: rule, detail: 'Ap\u202Ep' }))).shown[0]?.options.body).toBe('Ap?p is not keeping a rule')
    const long = (await pushed(payload({ agency: rule, detail: 'L'.repeat(500) }))).shown[0]?.options.body ?? ''
    expect(long).toBe('L'.repeat(240) + ' is not keeping a rule')
  })

  it('cuts a long title and body', async () => {
    const shown = (await pushed(payload({ ...request, label: 'T'.repeat(500), detail: 'B'.repeat(500) }))).shown[0]
    expect(shown?.title).toBe('A request for you')
    expect(shown?.options.body.length).toBe(240)
  })

  it('cuts a request’s body by characters inside its quotes, never through an emoji, and keeps the closing quote', async () => {
    const isWhole = (text: string) => !/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(text)
    for (const [language, close] of [['en-US', '\u201d'], ['ja-JP', '\u300d']] as const) {
      // An emoji lands on every place the cut could fall: two UTF-16 units each, one character.
      for (const lead of ['', 'x']) {
        const detail = lead + '\u{1F600}'.repeat(300)
        const body = (await pushed(payload({ ...request, label: 'App', detail }), [], language)).shown[0]?.options.body ?? ''
        expect(isWhole(body), `${language} ${lead}: ${body}`).toBe(true)
        expect(body.endsWith('\u2026' + close), `${language}: ${body}`).toBe(true)
        expect(Array.from(body).length).toBe(240)
      }
    }
    const label = (await pushed(payload({ ...request, label: 'x' + '\u{1F600}'.repeat(200), detail: 'Ship it' }))).shown[0]?.options.body ?? ''
    expect(isWhole(label), label).toBe(true)
    // A title that just fits (240 less `App: “”`) is whole; an emoji in the label counts as one character there too.
    const fits = (await pushed(payload({ ...request, label: 'App', detail: 'y'.repeat(233) }))).shown[0]?.options.body ?? ''
    expect(fits).toBe('App: \u201c' + 'y'.repeat(233) + '\u201d')
    const smiling = (await pushed(payload({ ...request, label: 'A\u{1F600}', detail: 'y'.repeat(500) }))).shown[0]?.options.body ?? ''
    expect(Array.from(smiling).length).toBe(240)
  })
})

describe('a tap on a notification', () => {
  async function tapped(url: unknown, windows: FakeWindow[]) {
    const worker = startWorker(network, { windows })
    let closed = false
    await worker.run('notificationclick', undefined, { notification: { close: () => void (closed = true), data: { url } } })
    return { worker, closed }
  }

  it('brings an open window forward and takes it to the request', async () => {
    const open = window()
    const { worker, closed } = await tapped('/desk?item=acme%3Aapp%3Ar-1', [open])
    expect([closed, open.focusCalls, open.navigated, worker.opened]).toEqual([true, 1, ['/desk?item=acme%3Aapp%3Ar-1'], []])
  })

  it('prefers the window that is in front, and opens one when there is none', async () => {
    const back = window()
    const front = window({ focused: true })
    await tapped('/devices', [back, front])
    expect([back.focusCalls, front.focusCalls]).toEqual([0, 1])
    expect((await tapped('/devices', [])).worker.opened).toEqual(['/devices'])
  })

  it('opens a window at the request when the one in front cannot be taken there', async () => {
    const stuck = window({ focused: true, navigate: () => Promise.reject(new Error('not controlled')) })
    const { worker } = await tapped('/desk?item=acme%3Aapp%3Ar-1', [stuck])
    expect([stuck.focusCalls, worker.opened]).toEqual([1, ['/desk?item=acme%3Aapp%3Ar-1']])
    const noNavigate = window({ focused: true })
    delete (noNavigate as { navigate?: unknown }).navigate
    expect((await tapped('/devices', [noNavigate])).worker.opened).toEqual(['/devices'])
  })

  it('opens only a path of the app: anything else leads to the desk', async () => {
    for (const bad of ['https://evil.example/', '//evil.example/x', '/\\evil.example/x', '/\t/evil.example/x', '/\n//evil.example', '/ /evil', '/desk\u0001x', '/desk\u007f', '/desk\u001f?item=1', 'javascript:alert(1)', undefined, 7, '']) {
      expect((await tapped(bad, [])).worker.opened, String(bad)).toEqual(['/desk'])
    }
  })
})

describe('a subscription the browser ended', () => {
  it('is taken again with the same options, and the open windows are told so that the page registers it', async () => {
    const open = window()
    const worker = startWorker(network, { windows: [open] })
    const options = { userVisibleOnly: true, applicationServerKey: new Uint8Array([4, 1]) }
    await worker.run('pushsubscriptionchange', undefined, { oldSubscription: { options } })
    expect(worker.subscribed).toEqual([options])
    expect(open.messages).toEqual([{ type: 'push-subscription-changed' }])
  })

  it('tells the windows even when it has no old subscription to take again', async () => {
    const open = window()
    const worker = startWorker(network, { windows: [open] })
    await worker.run('pushsubscriptionchange')
    expect([worker.subscribed, open.messages]).toEqual([[], [{ type: 'push-subscription-changed' }]])
  })
})

describe('a label in a notice, against the shared cases of the page’s own helper', () => {
  const bodyOf = async (detail: string) => (await pushed(payload({ agency: { type: 'device' }, detail }))).shown[0]?.options.body

  it('says each case of the shared file as the page does: a mark for each hidden character, first, and the trim after it', async () => {
    for (const one of sharedHidden.cases) {
      const shown = printable(one.text).trim().slice(0, 240)
      expect(await bodyOf(one.text), JSON.stringify(one.text)).toBe(shown === '' ? 'A device is waiting to be added' : `Device “${shown}” is waiting to be added`)
      expect(printable(one.text), 'the shared file and the page agree').toBe(one.printable)
    }
  })

  it('says a mark for every code point of every range, in the middle of a label and at its ends', async () => {
    for (const [from, to] of hiddenRanges) {
      for (let code = from; code <= to; code++) {
        const hidden = String.fromCodePoint(code)
        expect(await bodyOf(`a${hidden}b`), `U+${code.toString(16)} inside`).toBe('Device “a?b” is waiting to be added')
        expect(await bodyOf(`a${hidden}`), `U+${code.toString(16)} last`).toBe('Device “a?” is waiting to be added')
        expect(await bodyOf(`${hidden}a`), `U+${code.toString(16)} first`).toBe('Device “?a” is waiting to be added')
      }
    }
  })
})

describe('a label in a notice', () => {
  it('has each character that reorders or hides a line printed as a mark, in the device’s label, the team’s label, and a request’s title', async () => {
    const device = (await pushed(payload({ agency: { type: 'device' }, detail: 'Pi\u202Exel' }))).shown[0]
    expect(device?.options.body).toBe('Device “Pi?xel” is waiting to be added')
    const request = (await pushed(payload({ agency: { org: 'acme', team: 'app', request: 'r-1' }, label: 'Ap\u200Bp', detail: 'Ship\u202Eit' }))).shown[0]
    expect([request?.title, request?.options.body]).toEqual(['A request for you', 'Ap?p: \u201cShip?it\u201d'])
  })

  it('keeps the joiners that scripts and emoji need', async () => {
    expect((await pushed(payload({ agency: { type: 'device' }, detail: '👩\u200D💻 Phone' }))).shown[0]?.options.body).toBe('Device “👩\u200D💻 Phone” is waiting to be added')
  })
})

describe('a recovery of an org that was started', () => {
  const recovery = { agency: { type: 'recovery', org: 'acme' }, badge: 0, title: 'A recovery of acme was started', body: 'It takes effect at Dec 1, 9:30 AM. If you did not start it, sign any version of the org now.' }
  const START = '2026-12-01T09:30:00Z'
  const FINISH = '2026-12-04T09:30:00Z'
  const shownAt = (iso: string, language: string): string => new Intl.DateTimeFormat(language, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(new Date(iso))

  it('is worded by the page in its own words, not the node’s, tagged by the org, and leads to the desk, where the notice is', async () => {
    expect((await pushed(payload(recovery))).shown).toEqual([{ title: 'Agency', options: { body: 'A recovery of acme was started. Open the desk to see it.', icon: '/icons/icon-192.png', tag: 'recovery/acme', data: { url: '/desk' } } }])
  })

  it('says it in Japanese', async () => {
    expect((await pushed(payload(recovery), [], 'ja-JP')).shown[0]).toMatchObject({ title: 'Agency', options: { body: 'acme の組織の鍵の復旧が始まりました。インボックスで確認してください。', tag: 'recovery/acme' } })
  })

  it('carries the times, in the viewer’s locale, when the node gives them', async () => {
    const timed = { agency: { ...recovery.agency, startedAt: START, finishesAt: FINISH }, badge: 0 }
    const offset = { agency: { ...recovery.agency, finishesAt: '2026-12-04T18:30:00.5+09:00' }, badge: 0 }
    expect((await pushed(payload(offset), [], 'en-US')).shown[0]?.options.body).toBe(`A recovery of acme was started. It takes effect at ${shownAt(FINISH, 'en-US')}. Open the desk to see it.`)
    expect((await pushed(payload(timed), [], 'en-US')).shown[0]?.options.body).toBe(`A recovery of acme was started at ${shownAt(START, 'en-US')}. It takes effect at ${shownAt(FINISH, 'en-US')}. Open the desk to see it.`)
    expect((await pushed(payload(timed), [], 'ja-JP')).shown[0]?.options.body).toBe(`acme の組織の鍵の復旧が始まりました（${shownAt(START, 'ja-JP')}）。${shownAt(FINISH, 'ja-JP')} に有効になります。インボックスで確認してください。`)
  })

  it('leaves out a time that is not one, and says the one that is', async () => {
    const half = { agency: { ...recovery.agency, startedAt: 'yesterday', finishesAt: FINISH }, badge: 0 }
    expect((await pushed(payload(half), [], 'en-US')).shown[0]?.options.body).toBe(`A recovery of acme was started. It takes effect at ${shownAt(FINISH, 'en-US')}. Open the desk to see it.`)
    for (const bad of [7, null, '', {}, '5', '12', '2026', 'Mar 3', '2026-12-04', '2026-12-04T09:30:00', 'Dec 4, 2026 09:30 UTC']) expect((await pushed(payload({ agency: { ...recovery.agency, finishesAt: bad }, badge: 0 }))).shown[0]?.options.body, String(bad)).toBe('A recovery of acme was started. Open the desk to see it.')
  })

  it('names no org, and has no tag, when the id is not a plain one', async () => {
    const odd = { agency: { type: 'recovery', org: 'a/b' }, badge: 0 }
    expect((await pushed(payload(odd))).shown[0]).toMatchObject({ title: 'Agency', options: { body: 'A recovery of an org was started. Open the desk to see it.', data: { url: '/desk' } } })
    expect((await pushed(payload(odd))).shown[0]?.options.tag).toBeUndefined()
  })

  it('is not taken for a request, whose address it does not have', async () => {
    expect((await pushed(payload({ agency: { type: 'recovery', org: 'acme', team: 'app', request: 'r-1' }, badge: 0 }))).shown[0]?.options.data.url).toBe('/desk')
  })
})

describe('a change that waits for the root key', () => {
  const held = { agency: { type: 'root', org: 'acme', id: '0123456789abcdef', waiting: 1 }, badge: 0, title: 'A change to acme waits for the root key', body: 'add member carol (Carol). Run agency root-sign on the root key\'s node to sign it.' }

  it('is worded by the page in its own words, tagged by the change’s id, and leads to the desk, where it is an item', async () => {
    expect((await pushed(payload(held))).shown).toEqual([{ title: 'Agency', options: { body: 'A change to acme waits for the root key’s signature. Open the desk to see it.', icon: '/icons/icon-192.png', tag: 'root/0123456789abcdef', data: { url: '/desk' } } }])
  })

  it('does not say the node’s English, which names a member or a device by its label', async () => {
    expect(JSON.stringify((await pushed(payload(held))).shown)).not.toMatch(/carol|Carol|add member/)
  })

  it('says how many wait when more than one does', async () => {
    const many = { agency: { ...held.agency, waiting: 3 }, badge: 0 }
    expect((await pushed(payload({ agency: { ...held.agency, waiting: 9999 }, badge: 0 }))).shown[0]?.options.body).toContain('9999 changes to acme wait')
    expect((await pushed(payload(many))).shown[0]?.options.body).toBe('3 changes to acme wait for the root key’s signature. Open the desk to see them.')
    expect((await pushed(payload(many), [], 'ja-JP')).shown[0]?.options.body).toBe('acme の変更 3 件が、組織の鍵の署名を待っています。インボックスで確認してください。')
    for (const bad of [0, -2, 1.5, '3', null, 1e21, 10_000, 10_000_000]) expect((await pushed(payload({ agency: { ...held.agency, waiting: bad }, badge: 0 }))).shown[0]?.options.body, String(bad)).toBe('A change to acme waits for the root key’s signature. Open the desk to see it.')
  })

  it('says it in Japanese', async () => {
    expect((await pushed(payload(held), [], 'ja-JP')).shown[0]).toMatchObject({ title: 'Agency', options: { body: 'acme の変更が、組織の鍵の署名を待っています。インボックスで確認してください。', tag: 'root/0123456789abcdef' } })
  })

  it('names no org, and has no tag, when the identifiers are not plain ones', async () => {
    const odd = { agency: { type: 'root', org: 'a/b', id: 'x y', waiting: 1 }, badge: 0 }
    const [shown] = (await pushed(payload(odd))).shown
    expect(shown?.options.body).toBe('A change waits for the root key’s signature. Open the desk to see it.')
    expect(shown?.options.tag).toBeUndefined()
    expect(shown?.options.data.url).toBe('/desk')
  })
})
