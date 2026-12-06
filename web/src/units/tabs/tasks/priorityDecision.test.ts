import { PRIORITY_CHOICES, priorityAnswer } from './priorityDecision'

describe('a priority as a decision', () => {
  it('names the ticket by the target the node gave, the team that reports it, and the pick as the choice with no text', () => {
    expect(priorityAnswer({ org: 'acme', team: 'site' }, 'app#12', 'high', 'Store the key', 'High')).toEqual({
      org: 'acme',
      team: 'site',
      answerWith: { kind: 'prioritize', target: 'app#12' },
      title: 'Store the key',
      text: '',
      choice: 'high',
      choiceLabel: 'High',
    })
  })

  it('offers the five priorities and clearing, which is none', () => {
    expect(PRIORITY_CHOICES).toEqual(['highest', 'high', 'medium', 'low', 'deferred', 'none'])
  })
})
