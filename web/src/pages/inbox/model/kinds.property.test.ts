import fc from 'fast-check'
import type { Me } from '@/api/clientApi'
import { sampleTeamView, type RequestKind } from '@/api/teamview'
import { teamOf } from '@/test/views'
import { openItems, type DeskItem } from '@/entities/request'
import { actionsOf } from '../ui/decide/DecideBox'
import { requestEntryOf } from './entries'
import { isRepliedTo } from './kinds'

// The property: the inbox lists every request as one kind, and the open request still acts by its kind on the wire. Only a question is replied to; a proposal, a
// pending decision and any kind this client does not know are decided, with a comment offered only where there are options to decide among. Bounds: the kind is one
// of the three the protocol names or any other string, the options 0 to 4, and the draft any words with or without a pick.
const me = { orgs: [{ id: 'acme', label: 'Acme', teams: [] }] } as unknown as Me
const [base] = openItems([teamOf(sampleTeamView)]) as [DeskItem]

const kinds = fc.oneof(fc.constantFrom<string>('proposal', 'pendingDecision', 'question'), fc.string())
const options = fc.array(fc.record({ key: fc.string({ minLength: 1, maxLength: 4 }), text: fc.string({ maxLength: 20 }), isRecommended: fc.boolean() }), { maxLength: 4 })
const drafts = fc.record({ text: fc.string({ maxLength: 40 }), choice: fc.option(fc.string({ minLength: 1, maxLength: 4 }), { nil: null }) })

describe('a request of any kind', () => {
  it('is listed as one kind, and is replied to only when it is a question, with a comment offered only on a decided kind with options', () => {
    fc.assert(
      fc.property(kinds, options, drafts, (kind, given, draft) => {
        const item: DeskItem = { ...base, request: { ...base.request, kind: kind as RequestKind, options: given } }
        const isQuestion = kind === 'question'
        expect(requestEntryOf(me, item).kind).toBe('request')
        expect(isRepliedTo(kind as RequestKind)).toBe(isQuestion)
        const actions = actionsOf(item, draft)
        expect(actions.primary).toBe(isQuestion ? 'reply' : 'decide')
        expect(actions.hasComment).toBe(!isQuestion && given.length > 0)
      }),
    )
  })
})
