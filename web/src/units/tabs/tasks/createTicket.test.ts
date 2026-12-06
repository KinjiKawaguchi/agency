import { createTicketAnswer, NEW_TICKET_PRIORITIES, titleOf, titleProblem, TITLE_MOST } from './createTicket'

describe('the title of a new ticket', () => {
  it('is trimmed as the node trims it', () => {
    expect(titleOf('  Fix the link \n')).toBe('Fix the link')
  })

  it(`is at most ${TITLE_MOST} characters once trimmed, counted as the node counts them`, () => {
    expect(titleProblem('あ'.repeat(TITLE_MOST))).toBeUndefined()
    expect(titleProblem(`  ${'あ'.repeat(TITLE_MOST)}  `)).toBeUndefined()
    expect(titleProblem('あ'.repeat(TITLE_MOST + 1))).toBe('long')
    // A character outside the basic plane is one character to the node, two to a string's length.
    expect(titleProblem('😀'.repeat(TITLE_MOST))).toBeUndefined()
    expect(titleProblem('😀'.repeat(TITLE_MOST + 1))).toBe('long')
  })

  it('is not empty, and not only spaces or line breaks', () => {
    for (const typed of ['', ' ', '\t\n', '   　 ']) expect(titleProblem(typed), JSON.stringify(typed)).toBe('empty')
  })

  it('holds no line break, tab or character that hides or reorders text', () => {
    for (const typed of ['two\nlines', 'one\rtwo', 'tab\tinside', 'bidi\u202etext', 'zero\u200bwidth']) expect(titleProblem(typed), JSON.stringify(typed)).toBe('hidden')
    expect(titleProblem('A question? Yes — 質問 ?')).toBeUndefined()
  })
})

describe('the decision to make a ticket', () => {
  const scope = { org: 'acme', team: 'app' }

  it('names the place the node gave, carries the trimmed title as the text and the title the node keeps in its log, and the priority as the choice', () => {
    expect(createTicketAnswer(scope, 'app#10', '  Fix the sign-in link ', 'high', 'High')).toEqual({
      org: 'acme',
      team: 'app',
      answerWith: { kind: 'createTicket', target: 'app#10' },
      title: 'Fix the sign-in link',
      text: 'Fix the sign-in link',
      choice: 'high',
      choiceLabel: 'High',
    })
  })

  it('leaves the choice out when the owner chose no priority', () => {
    const answer = createTicketAnswer(scope, 'app', 'Fix it', undefined, undefined)
    expect(answer).toEqual({ org: 'acme', team: 'app', answerWith: { kind: 'createTicket', target: 'app' }, title: 'Fix it', text: 'Fix it' })
    expect('choice' in answer).toBe(false)
  })

  it('offers the five priorities and not `none`, which a new ticket has no priority to clear with', () => {
    expect(NEW_TICKET_PRIORITIES).toEqual(['highest', 'high', 'medium', 'low', 'deferred'])
  })
})
