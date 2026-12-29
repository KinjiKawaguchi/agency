import { failing, JUDGING, recorded } from './judging'

const OVER = ['The script is 101 kB; the budget is 100 kB.', 'The style is 11 kB; the budget is 10 kB.']

describe('what is over a limit', () => {
  it('fails: the limits are judged', () => {
    expect(failing(OVER, JUDGING)).toEqual(OVER)
    expect(recorded(OVER, JUDGING)).toEqual([])
  })

  it('fails, all of it, while the limits are judged, and nothing is only told', () => {
    expect(failing(OVER, 'judge')).toEqual(OVER)
    expect(recorded(OVER, 'judge')).toEqual([])
  })

  it('is told, all of it, while the limits are recorded, and nothing fails', () => {
    expect(failing(OVER, 'record')).toEqual([])
    expect(recorded(OVER, 'record')).toEqual(OVER)
  })

  it('is nothing in either when every limit is met', () => {
    for (const judging of ['judge', 'record'] as const) expect([...failing([], judging), ...recorded([], judging)]).toEqual([])
  })
})
