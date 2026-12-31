import type { TeamSnapshot } from '@/api/clientApi'
import { toTeam } from '@/api/teams'
import { sampleTeamView } from '@/api/teamview'
import { teamOf, withRequestFor } from '@/test/views'
import { blockedPeople, canDecide, openItems, situationOf, stepKey, stepSelection, waitingPerTeam } from './items'

const views = [teamOf(sampleTeamView)]

describe('openItems', () => {
  it('orders by group (the decisions asked for, then the questions), then the newest post first', () => {
    expect(openItems(views).map((item) => [item.group, item.request.title])).toEqual([
      ['proposal', 'Add a second frontend agent'],
      ['pendingDecision', 'Drop support for the old export format?'],
      ['question', 'Which database should the app use in production?'],
    ])
  })

  it('offers to put off what waits for the viewer on a node that can hold it, and nothing that is someone else’s', () => {
    const [mine, other] = sampleTeamView.requests
    if (mine === undefined || other === undefined) throw new Error('the sample has two requests')
    const team = teamOf(sampleTeamView, 'owner', [mine.id])
    const offered = (hasGroups: boolean) => openItems([{ ...team, hasGroups }]).filter((item) => item.canPutOff).map((item) => item.request.id)
    expect(offered(true)).toEqual([mine.id])
    expect(offered(false)).toEqual([])
  })

  it('lists the request with the newest post first within its group: a reply moves it up', () => {
    const replied = {
      ...sampleTeamView,
      requests: sampleTeamView.requests.map((request) => (request.title === 'Drop support for the old export format?' ? { ...request, thread: [{ from: 'board', text: 'Any news?', at: '2026-11-25T08:00:00Z' }] } : request)),
    }
    expect(openItems([teamOf(replied)]).map((item) => item.request.title)).toEqual(['Drop support for the old export format?', 'Add a second frontend agent', 'Which database should the app use in production?'])
  })

  it('puts a request whose post time cannot be read after the ones that can be read in its group, never first', () => {
    const questions = sampleTeamView.requests.filter((request) => request.kind === 'question')
    const first = questions[0]
    if (first === undefined) throw new Error('the sample has no question')
    const broken = { ...first, title: 'Broken time', createdAt: 'x', thread: undefined }
    const view = { ...sampleTeamView, requests: [broken, ...sampleTeamView.requests.map((request) => (request.kind === 'question' ? { ...request, title: `${request.title} (read)` } : request))] }
    const titles = openItems([teamOf(view)]).filter((item) => item.group === 'question').map((item) => item.request.title)
    expect(titles.at(-1)).toBe('Broken time')
    expect(titles).toHaveLength(questions.length + 1)
  })

  it('treats an absent addressee as the owner', () => {
    expect(openItems(views).every((item) => item.isMine)).toBe(true)
  })

  it('puts requests addressed to someone else in their own group, last', () => {
    const items = openItems([teamOf(withRequestFor('frontend'))])
    expect(items.map((item) => item.group)).toEqual(['proposal', 'pendingDecision', 'question', 'others'])
    expect(items.at(-1)?.decider?.label).toBe('Frontend')
  })
})

describe('the viewer in a team', () => {
  it('is whoever the node names, so a request with no addressee is theirs', () => {
    const asLead = openItems([teamOf(sampleTeamView, 'lead')])
    // The proposal names the owner explicitly, so it now belongs to someone else.
    expect(asLead.map((item) => [item.request.title, item.isMine])).toEqual([
      ['Drop support for the old export format?', true],
      ['Which database should the app use in production?', true],
      ['Add a second frontend agent', false],
    ])
  })
})

describe('whose a request is', () => {
  const ids = sampleTeamView.requests.map((request) => request.id)

  it('is the node’s call: what it lists as the viewer’s is theirs, whatever `to` says', () => {
    // A request addressed to a runtime name the desk has never heard of, which the node gives to the owner.
    const view = withRequestFor('someone-unmapped')
    const extra = view.requests.at(-1)?.id ?? ''
    const items = openItems([teamOf(view, 'owner', [...ids, extra])])
    expect(items.every((item) => item.isMine)).toBe(true)
    expect(items.find((item) => item.request.id === extra)?.group).toBe('question')
  })

  it('does not take a request for the viewer’s because `to` is absent, when the node does not list it', () => {
    // A team where the viewer is not the owner: the node leaves the unaddressed requests out of `mine`.
    const items = openItems([teamOf(sampleTeamView, 'lead', [])])
    expect(items.map((item) => item.isMine)).toEqual([false, false, false])
    expect(items.map((item) => item.group)).toEqual(['others', 'others', 'others'])
    expect(items.every((item) => !canDecide(item))).toBe(true)
  })

  it('lists exactly what the node lists, and none from a node that sends no `mine`, so nothing is decidable on a guess', () => {
    expect(toTeam({ view: sampleTeamView, viewer: 'owner', mine: [], waitingOnViewer: [], source: { kind: 'local' } }).mine.size).toBe(0)
    const oldNode = { view: sampleTeamView, viewer: 'owner', source: { kind: 'local' } } as unknown as TeamSnapshot
    expect(toTeam(oldNode).mine.size).toBe(0)
    expect(toTeam({ view: sampleTeamView, viewer: 'owner', mine: ['x'], waitingOnViewer: [], source: { kind: 'local' } }).mine).toEqual(new Set(['x']))
  })
})

describe('a team that does not address the viewer', () => {
  it('has nobody waiting on them, even if `waitingOn` names the owner, and nothing is theirs', () => {
    const team = { ...teamOf(sampleTeamView), viewer: undefined, mine: new Set<string>(), waitingOnViewer: new Set<string>() }
    expect(situationOf([team], openItems([team])).waitingOnYou).toBe(0)
    expect(openItems([team]).every((item) => !item.isMine)).toBe(true)
  })

  it('counts the people the node lists as waiting on the viewer', () => {
    const team = teamOf(sampleTeamView)
    expect(situationOf([team], openItems([team])).waitingOnYou).toBe(1)
    expect(situationOf([{ ...team, waitingOnViewer: new Set(['backend', 'lead']) }], []).waitingOnYou).toBe(2)
  })
})

describe('blockedPeople', () => {
  it('names the people who wait, not the work items', () => {
    const question = openItems(views).find((item) => item.group === 'question')
    expect(question?.request.blocks).toEqual(['backend', 'app#12'])
    expect(question && blockedPeople(question).map((person) => person.label)).toEqual(['Backend'])
  })
})

describe('canDecide', () => {
  it('allows the owner to decide what is addressed to them', () => {
    expect(openItems(views).every(canDecide)).toBe(true)
  })

  it('refuses a request addressed to someone else', () => {
    const others = openItems([teamOf(withRequestFor('frontend'))]).find((item) => item.group === 'others')
    expect(others && canDecide(others)).toBe(false)
  })
})

describe('situationOf', () => {
  it('counts the other people, not the owner', () => {
    expect(situationOf(views, openItems(views))).toEqual({ waitingOnYou: 1, working: 2, total: 4, mine: 3 })
  })
})

describe('selection', () => {
  const items = openItems(views)

  it('steps and stops at both ends', () => {
    expect(stepSelection(items, items[0]?.key, -1)).toBe(items[0]?.key)
    expect(stepSelection(items, items[0]?.key, 1)).toBe(items[1]?.key)
    expect(stepSelection(items, items[2]?.key, 1)).toBe(items[2]?.key)
  })

  it('opens the first key of the order with either step when nothing of the order is open', () => {
    const keys = ['a', 'b', 'c']
    for (const step of [1, -1] as const) {
      expect(stepKey(keys, undefined, step)).toBe('a')
      expect(stepKey(keys, 'folded', step)).toBe('a')
    }
    expect(stepKey([], undefined, 1)).toBeUndefined()
  })

  it('steps from an open key through the order and stops at both ends', () => {
    const keys = ['a', 'b', 'c']
    expect(stepKey(keys, 'a', -1)).toBe('a')
    expect(stepKey(keys, 'a', 1)).toBe('b')
    expect(stepKey(keys, 'b', -1)).toBe('a')
    expect(stepKey(keys, 'c', 1)).toBe('c')
  })
})

describe('waitingPerTeam', () => {
  it('counts what the node lists as the viewer’s in each team of the org, and leaves out a team with none and a team of another org', () => {
    const none = teamOf(sampleTeamView, 'owner', [])
    const some = teamOf(sampleTeamView)
    const elsewhere = teamOf({ ...sampleTeamView, org: 'lab' })
    expect(some.mine.size).toBeGreaterThan(0)
    expect(waitingPerTeam([none, some, elsewhere], sampleTeamView.org).map(({ team, count }) => [team, count])).toEqual([[some, some.mine.size]])
    expect(waitingPerTeam([none], sampleTeamView.org)).toEqual([])
  })
})

it('keeps held and discussed requests answerable while only waiting requests contribute to counts', () => {
  const team = teamOf(sampleTeamView)
  const [first, second, third] = sampleTeamView.requests.map(({ id }) => id)
  if (!first || !second || !third) throw new Error('Three requests are needed')
  const apart = { ...team, mine: new Set([first]), changed: new Set([first]), held: new Map([[second, { at: '2026-12-24T09:00:00Z' }]]), inTalk: new Map([[third, { isUnread: false }]]) }
  const items = openItems([apart])
  expect(items.filter(canDecide)).toHaveLength(3)
  expect(items.filter((item) => item.hasChanged).map(({ request }) => request.id)).toEqual([first])
  expect(situationOf([apart], items).mine).toBe(1)
  expect(waitingPerTeam([apart], team.view.org).map(({ count }) => count)).toEqual([1])
})

it('leaves a request in talk readable on the team’s turn without offering to decide it', () => {
  const team = teamOf(sampleTeamView)
  const [proposal] = team.view.requests
  if (proposal === undefined) throw new Error('the sample has no request')
  const inTalk = new Map([[proposal.id, { isUnread: false }]])
  const requests = [{ ...proposal, waiting: 'team' as const }]
  const [item] = openItems([{ ...team, mine: new Set(), inTalk, view: { ...team.view, requests } }])
  if (item === undefined) throw new Error('the request is missing')
  expect(item.inTalk).toEqual({ isUnread: false })
  expect(item.isMine).toBe(true)
  expect(canDecide(item)).toBe(false)
})
