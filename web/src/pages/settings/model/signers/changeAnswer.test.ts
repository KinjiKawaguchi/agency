import { answerOf } from './changeAnswer'

describe('what the node answered to a device change', () => {
  it('takes pending as the held change, an unknown outcome with a message as its message, and the rest as done', () => {
    expect(answerOf({ outcome: 'pending', message: 'm' })).toEqual({ status: 'pending' })
    expect(answerOf({ outcome: 'pending' })).toEqual({ status: 'pending' })
    expect(answerOf({ outcome: 'frozen', message: 'm' })).toEqual({ status: 'unknown', message: 'm' })
    expect(answerOf({ outcome: 'constructor', message: 'm' }), 'a name every object has is not a known outcome').toEqual({ status: 'unknown', message: 'm' })
    for (const value of [{ outcome: 'frozen' }, { outcome: 'frozen', message: '' }, { outcome: 'applied' }, { outcome: 'queued', message: 'm' }, { outcome: 'delivered' }, null, 'pending', undefined]) expect(answerOf(value), String(value)).toEqual({ status: 'done' })
  })
})
