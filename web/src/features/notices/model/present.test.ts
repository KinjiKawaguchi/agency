import type { ConversationAnswer } from '@/api/conversationAnswers'
import type { DecisionLog, DeviceList } from '@/api/clientApi'
import { sampleTeamView } from '@/api/teamview'
import { en } from '@/i18n/en'
import { ja } from '@/i18n/ja'
import { teamOf } from '@/test/views'
import type { NoticeEvent } from './engine'
import { noticesFor, type Lookups } from './present'

const team = teamOf(sampleTeamView)
const request = sampleTeamView.requests[0]!
const blockedItem = sampleTeamView.work.find((item) => item.blocked !== undefined)!
const devices = { orgs: [], requests: [{ label: 'Phone', publicKey: 'k1', deviceId: 'd-1', pairingCode: 'a', requestedAt: '2026-11-24T12:00:00Z' }] } as DeviceList
const decisions = {
  entries: [
    { id: 'd1', title: 'Add a second frontend agent', state: { kind: 'refused', message: 'Not the right team.' } },
    { id: 'd2', title: 'Rename the export endpoint', state: { kind: 'queued', attempts: 0, nextAt: '2026-11-24T12:00:00Z' } },
  ],
} as DecisionLog
const lookups: Lookups = { teams: [team], devices, decisions }
const on = { onDevices: false }
const e = (kind: NoticeEvent['kind'], key: string): NoticeEvent => ({ kind, key })

describe('what the viewer is told', () => {
  it('names a request, with its team, when one arrives, and counts them when several do', () => {
    expect(noticesFor([e('request', `request:acme/app/${request.id}`)], lookups, en, on)).toEqual([{ tone: 'info', target: { to: '/desk', item: `acme:app:${request.id}` }, tag: `request/acme/app/${request.id}`, message: `A request waits for you: ${request.title} (${sampleTeamView.label}).`, plain: 'A request is waiting for you' }])
    expect(noticesFor([e('request', `request:acme/app/${request.id}`), e('request', 'request:acme/app/r-2')], lookups, en, on)[0]?.message).toBe('2 requests now wait for you.')
  })

  it('names a participant who waits, and a work item that is blocked, by their labels and titles', () => {
    const person = sampleTeamView.people[1]!
    expect(noticesFor([e('participant', `participant:acme/app/${person.id}`)], lookups, en, on)[0]?.message).toBe(`${person.label} is waiting for you.`)
    expect(noticesFor([e('blocked', `blocked:acme/app/${blockedItem.ref}`)], lookups, en, on)[0]?.message).toBe(`Blocked: ${blockedItem.title} (${sampleTeamView.label}): ${en.notices.blockedReasons[blockedItem.blocked!.reason]}.`)
  })

  it('names a device that asks, and says nothing of it on the devices screen, which lists devices itself', () => {
    expect(noticesFor([e('device', 'device:k1')], lookups, en, on)[0]?.message).toBe('Phone asks to be added as a device.')
    expect(noticesFor([e('device', 'device:k1')], lookups, en, { onDevices: true })).toEqual([])
  })

  it('shows a refused decision as an error with the node’s reason, and a queued one as news', () => {
    expect(noticesFor([e('decision', 'decision:d1:refused')], lookups, en, on)).toEqual([{ tone: 'error', target: { to: '/desk' }, tag: 'decision/d1', message: 'A decision “Add a second frontend agent” was refused: Not the right team.', plain: 'A decision was refused' }])
    expect(noticesFor([e('decision', 'decision:d2:queued')], lookups, en, on)[0]).toMatchObject({ tone: 'info', message: 'A decision “Rename the export endpoint” is saved, not delivered: its node cannot be reached yet.' })
  })

  it('tells a decision that may have taken effect as that, in both languages, apart from the refused ones, and opens its card', () => {
    const cutShort = { kind: 'refused', message: 'The node stopped.', code: 'envelopeCutShort' }
    const entries = [{ id: 'c1', title: 'Ship it?', state: cutShort }, { id: 'c2', state: cutShort }, ...(lookups.decisions?.entries ?? [])]
    const log = { ...lookups, decisions: { entries } as unknown as DecisionLog }
    const one = [e('decision', 'decision:c1:refused')]
    expect(noticesFor(one, log, en, on)).toEqual([{ tone: 'error', target: { to: '/desk', item: 'decided:c1' }, tag: 'decision/c1', message: 'Not known if the decision “Ship it?” took effect', plain: 'Not known if a decision took effect' }])
    expect(noticesFor(one, log, ja, on)[0]).toMatchObject({ message: '「Ship it?」の決定は、反映されたか分かりません', plain: '反映されたか分からない決定があります' })
    expect(noticesFor([e('decision', 'decision:c2:refused')], log, en, on)[0]?.message).toBe('Not known if a decision took effect')
    expect(noticesFor([e('decision', 'decision:c2:refused')], log, ja, on)[0]?.message).toBe('反映されたか分からない決定があります')
    const all = noticesFor([...one, e('decision', 'decision:c2:refused'), e('decision', 'decision:d1:refused')], log, en, on)
    expect(all.map(({ message, target }) => [message, target])).toEqual([['Not known if 2 decisions took effect', { to: '/desk' }], ['A decision “Add a second frontend agent” was refused: Not the right team.', { to: '/desk' }]])
  })

  it('does not break on an id with a colon, or on what it has no lookup for', () => {
    expect(noticesFor([e('decision', 'decision:x:y:applied')], { teams: [], devices: undefined, decisions: undefined }, en, on)[0]?.message).toBe('A decision was applied.')
    expect(noticesFor([e('request', 'request:lab/none/r-9')], { teams: [], devices: undefined, decisions: undefined }, en, on)[0]?.message).toBe('A request waits for you: r-9 (none).')
  })

  it('shows at most three, and counts the rest in the last', () => {
    const events = [e('request', 'request:acme/app/r-1'), e('participant', 'participant:acme/app/backend'), e('blocked', `blocked:acme/app/${blockedItem.ref}`), e('device', 'device:k1'), e('decision', 'decision:d2:queued')]
    const shown = noticesFor(events, lookups, en, on)
    expect(shown).toHaveLength(3)
    expect(shown[2]?.message).toBe('3 more things are new.')
  })

  it('says nothing when nothing is new', () => {
    expect(noticesFor([], lookups, en, on)).toEqual([])
  })

  it('reads in Japanese', () => {
    expect(noticesFor([e('device', 'device:k1')], lookups, ja, on)[0]?.message).toBe('ブラウザやアプリ「Phone」が登録を待っています')
    expect(noticesFor([e('decision', 'decision:d1:refused')], lookups, ja, on)[0]?.message).toBe('「Add a second frontend agent」の決定は断られました: Not the right team.')
  })

  it('says in Japanese what the iPhone banner says, kind by kind', () => {
    // The words of apple/AgencyKit/Sources/AgencyModel/Wording/JaNews.swift: both clients tell the same news the same way.
    const person = sampleTeamView.people[1]!
    const at = (kind: NoticeEvent['kind'], key: string, count = 1): string[] => noticesFor(Array.from({ length: count }, (_, index) => e(kind, count === 1 ? key : `${key}-${index}`)), lookups, ja, on).map((one) => one.message)
    expect(at('request', `request:acme/app/${request.id}`)).toEqual([`${sampleTeamView.label}: 「${request.title}」があなたを待っています`])
    expect(at('request', 'request:acme/app/r', 3)).toEqual(['3 件のリクエストがあなたを待っています'])
    expect(at('participant', `participant:acme/app/${person.id}`)).toEqual([`${person.label} があなたの返事を待っています`])
    expect(at('participant', 'participant:acme/app/p', 2)).toEqual(['メンバー 2 人があなたの返事を待っています'])
    expect(at('blocked', `blocked:acme/app/${blockedItem.ref}`)).toEqual([`${sampleTeamView.label}: 「${blockedItem.title}」が止まりました (${ja.notices.blockedReasons[blockedItem.blocked!.reason]})`])
    expect(at('blocked', 'blocked:acme/app/x', 2)).toEqual(['2 件の仕事が止まりました'])
    expect(at('device', 'device:k1')).toEqual(['ブラウザやアプリ「Phone」が登録を待っています'])
    expect(at('device', 'device:k', 2)).toEqual(['2 つのブラウザやアプリが登録を待っています'])
    expect(at('decision', 'decision:d2:queued')).toEqual(['「Rename the export endpoint」の決定は、ノードが預かっていて、まだチームに渡っていません'])
    expect(at('decision', 'decision:z:applied')).toEqual(['決定が反映されました'])
    expect(at('decision', 'decision:z:delivered')).toEqual(['決定が届きました'])
  })
})

describe('where a notice leads', () => {
  const targetOf = (event: NoticeEvent) => noticesFor([event], lookups, en, on)[0]?.target

  it('leads one request to that request on the desk, and several to the desk', () => {
    expect(targetOf(e('request', `request:acme/app/${request.id}`))).toEqual({ to: '/desk', item: `acme:app:${request.id}` })
    expect(noticesFor([e('request', 'request:acme/app/r-1'), e('request', 'request:acme/app/r-2')], lookups, en, on)[0]?.target).toEqual({ to: '/desk' })
  })

  it('keeps an id that holds a slash whole, as the desk names it', () => {
    expect(targetOf(e('request', 'request:acme/app/r-1/x'))).toEqual({ to: '/desk', item: 'acme:app:r-1/x' })
  })

  it('leads one participant who waits to the member they are and to their conversation', () => {
    const person = sampleTeamView.people[1]!
    const event = e('participant', `participant:acme/app/${person.id}`)
    const talked = { ...team, view: { ...team.view, people: team.view.people.map((one) => (one.id === person.id ? { ...one, talkWith: 'swe-1' } : one)) } }
    const at = (known: typeof team) => noticesFor([event], { ...lookups, teams: [known] }, en, on)[0]?.target
    const conversation = { org: 'acme', team: 'app', talkWith: 'swe-1' }
    expect(at({ ...talked, agentParties: new Map([[person.id, 'app-lead']]) })).toEqual({ to: '/talk', conversation, member: { org: 'acme', id: 'app-lead' } })
    expect(at({ ...talked, personParties: new Map([[person.id, 'alice']]) })).toEqual({ to: '/talk', conversation, member: { org: 'acme', id: 'alice' } })
    expect(at(talked)).toEqual({ to: '/talk', conversation })
    const { talkWith: _, ...silent } = person
    expect(at({ ...team, view: { ...team.view, people: [silent] }, agentParties: new Map([[person.id, 'app-lead']]) })).toEqual({ to: '/talk', member: { org: 'acme', id: 'app-lead' } })
  })

  it('leads several who wait to the conversations', () => {
    const events = [e('participant', 'participant:acme/app/backend'), e('participant', 'participant:acme/app/frontend')]
    expect(noticesFor(events, lookups, en, on)[0]?.target).toEqual({ to: '/talk' })
  })

  it('leads a blocked item to the page of its team’s unit, a device to the devices, a decision to the desk', () => {
    expect(targetOf(e('blocked', `blocked:acme/app/${blockedItem.ref}`))).toEqual({ to: '/org', org: 'acme', unit: 'app' })
    expect(targetOf(e('device', 'device:k1'))).toEqual({ to: '/devices' })
    expect(targetOf(e('decision', 'decision:d1:refused'))).toEqual({ to: '/desk' })
  })
})

describe('what a notice is named by, so that a browser shows one notification for one event', () => {
  const tagOf = (events: NoticeEvent[]) => noticesFor(events, lookups, en, on)[0]?.tag

  it('names one request by its organization, team, and id, and one decision by its id, and a device by its kind', () => {
    expect(tagOf([e('request', `request:acme/app/${request.id}`)])).toBe(`request/acme/app/${request.id}`)
    expect(tagOf([e('decision', 'decision:d1:refused')])).toBe('decision/d1')
    expect(tagOf([e('device', 'device:k1')])).toBe('device')
  })

  it('gives a notice of several events none, and one that no worker is told of none', () => {
    expect(tagOf([e('request', 'request:acme/app/r-1'), e('request', 'request:acme/app/r-2')])).toBeUndefined()
    expect(tagOf([e('device', 'device:k1'), e('device', 'device:k2')])).toBeUndefined()
    expect(tagOf([e('participant', `participant:acme/app/${sampleTeamView.people[1]!.id}`)])).toBeUndefined()
    expect(tagOf([e('blocked', `blocked:acme/app/${blockedItem.ref}`)])).toBeUndefined()
  })
})

describe('what a notice says when no title may leave the page', () => {
  const person = sampleTeamView.people[1]!
  const events = [
    e('request', `request:acme/app/${request.id}`),
    e('participant', `participant:acme/app/${person.id}`),
    e('blocked', `blocked:acme/app/${blockedItem.ref}`),
    e('device', 'device:k1'),
    e('decision', 'decision:d1:refused'),
    e('decision', 'decision:d2:queued'),
  ]
  const secrets = [request.title, sampleTeamView.label, person.label, blockedItem.title, 'Phone', 'Add a second frontend agent', 'Rename the export endpoint', 'Not the right team.', en.notices.blockedReasons[blockedItem.blocked!.reason]]

  it.each([['English', en], ['Japanese', ja]] as const)('has no title, label, team, or reason in it (%s)', (_language, messages) => {
    const notices = events.flatMap((event) => noticesFor([event], lookups, messages, on))
    expect(notices).toHaveLength(events.length)
    for (const notice of notices) {
      for (const secret of secrets) expect(notice.plain, `${notice.message} -> ${notice.plain}`).not.toContain(secret)
    }
    // The page's own words still name them.
    expect(notices[0]?.message).toContain(request.title)
  })

  it('says what the phone says for a push whose titles are hidden', () => {
    expect(noticesFor([events[0]!], lookups, en, on)[0]?.plain).toBe('A request is waiting for you')
    expect(noticesFor([events[3]!], lookups, en, on)[0]?.plain).toBe('A device is waiting to be added')
    expect(noticesFor([events[4]!], lookups, en, on)[0]?.plain).toBe('A decision was refused')
    expect(noticesFor([events[0]!], lookups, ja, on)[0]?.plain).toBe('あなたを待っているリクエストがあります')
    expect(noticesFor([events[3]!], lookups, ja, on)[0]?.plain).toBe('ブラウザやアプリが登録を待っています')
    expect(noticesFor([events[4]!], lookups, ja, on)[0]?.plain).toBe('決定が断られました')
  })

  it('keeps a count as it is: it names nothing', () => {
    const several = noticesFor([e('request', 'request:acme/app/r-1'), e('request', 'request:acme/app/r-2')], lookups, en, on)[0]
    expect(several?.plain).toBe('2 requests now wait for you.')
    expect(several?.plain).toBe(several?.message)
  })
})

describe('an agent’s reply, as a notice', () => {
  const conversation = (talkWith: string, label: string, replies: string[]): ConversationAnswer => ({
    org: 'acme',
    team: 'app',
    teamLabel: 'App',
    talkWith,
    label,
    isAwaitingReply: false,
    entries: replies.map((id) => ({ kind: 'reply' as const, id, at: '2026-11-29T12:05:00Z', text: 'A text that is never in a notice', inReplyTo: [] })),
  })
  const lookups = { teams: [], devices: undefined, decisions: undefined, conversations: [conversation('lead', 'Lead', ['p-1']), conversation('swe-1', 'SWE 1', ['p-2', 'p-3'])] }
  const events = (...ids: string[]) => ids.map((id) => ({ kind: 'reply' as const, key: `reply:acme/app/${id}` }))
  const notices = (some: ReturnType<typeof events>, onConversation?: { org: string; team: string; talkWith: string }) => noticesFor(some, lookups, en, { onDevices: false, onConversation })

  it('names the agent by its label, tags the notice by its conversation and leads there; the text is nowhere in it', () => {
    expect(notices(events('p-1'))).toEqual([
      { tone: 'info', target: { to: '/talk', conversation: { org: 'acme', team: 'app', talkWith: 'lead' } }, tag: 'reply/acme/app/lead', message: 'AI agent “Lead” replied', plain: 'An AI agent replied' },
    ])
    expect(JSON.stringify(notices(events('p-1')))).not.toContain('never in a notice')
  })

  it('counts replies from more than one, and leads to the Talk list with no tag', () => {
    expect(notices(events('p-1', 'p-2'))).toEqual([{ tone: 'info', target: { to: '/talk' }, message: '2 AI agents replied', plain: 'An AI agent replied' }])
  })

  it('counts the agents that replied, not their replies: one agent that replied twice is named and its conversation is opened', () => {
    expect(notices(events('p-2', 'p-3'))).toEqual([
      { tone: 'info', target: { to: '/talk', conversation: { org: 'acme', team: 'app', talkWith: 'swe-1' } }, tag: 'reply/acme/app/swe-1', message: 'AI agent “SWE 1” replied', plain: 'An AI agent replied' },
    ])
    expect(notices(events('p-1', 'p-2', 'p-3'))).toEqual([{ tone: 'info', target: { to: '/talk' }, message: '2 AI agents replied', plain: 'An AI agent replied' }])
  })

  it('tells nothing of a reply in the conversation that is open, and tells the others', () => {
    expect(notices(events('p-1'), { org: 'acme', team: 'app', talkWith: 'lead' })).toEqual([])
    expect(notices(events('p-1', 'p-2'), { org: 'acme', team: 'app', talkWith: 'lead' })).toMatchObject([{ message: 'AI agent “SWE 1” replied', tag: 'reply/acme/app/swe-1' }])
  })

  it('says it in Japanese with the same words as the push', () => {
    expect(noticesFor(events('p-1'), lookups, ja, { onDevices: false })[0]).toMatchObject({ message: 'エージェント「Lead」が返信しました', plain: 'エージェントが返信しました' })
  })
})
