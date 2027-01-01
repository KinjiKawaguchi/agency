import { sampleTeamView, type TeamRequest } from '@/api/teamview'
import { EMPTY_DRAFT } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { choiceOf, standingOf } from './choice'

const view = sampleTeamView
const [first] = view.requests
const item = (change: Partial<TeamRequest> = {}, rest: Partial<DeskItem> = {}): DeskItem => ({ key: 'acme:app:1', group: 'proposal', request: { ...(first as TeamRequest), ...change }, view, drafter: undefined, decider: undefined, isMine: true, relayedFor: undefined, ...rest })
const choice = choiceOf(item(), { ...EMPTY_DRAFT, choice: (first as TeamRequest).options[0]?.key ?? null }, 'alice')

describe('whether a held answer may still be signed', () => {
  it('is so while its request waits and says what it said', () => {
    expect(standingOf(choice, [item()])).toBe('same')
    // What others wrote under it since is no word of its author's: the answer stands.
    expect(standingOf(choice, [item({ thread: [] })])).toBe('same')
  })

  it.each<[string, Partial<TeamRequest>]>([
    ['its title', { title: 'Another title' }],
    ['its text', { context: 'Another text' }],
    ['its proposal document', { document: 'Another proposal' }],
    ['its explanation', { explanation: { summary: 'Another' } as unknown as NonNullable<TeamRequest['explanation']> }],
    ['its options', { options: [] }],
    ['its answer target', { answerWith: { kind: 'answer', target: 'another' } }],
    ['its recommendation', { options: (first as TeamRequest).options.map((option) => ({ ...option, isRecommended: !option.isRecommended })) }],
    ['the words of an option', { options: (first as TeamRequest).options.map((option) => ({ ...option, text: `${option.text}, and more` })) }],
    ['what an option means', { options: (first as TeamRequest).options.map((option) => ({ ...option, detail: 'Something else' })) }],
  ])('is not so once %s changed', (_what, change) => {
    expect(standingOf(choice, [item(change)])).toBe('changed')
  })

  it('is not so once its request is gone or is no longer the viewer’s', () => {
    expect(standingOf(choice, [])).toBe('gone')
    expect(standingOf(choice, [item({}, { isMine: false })])).toBe('gone')
  })

  it('is no longer waiting when another device puts it off or starts a discussion', () => {
    expect(standingOf(choice, [item({}, { held: { at: view.generatedAt } })])).toBe('gone')
    expect(standingOf(choice, [item({}, { inTalk: { isUnread: false } })])).toBe('gone')
  })
})
