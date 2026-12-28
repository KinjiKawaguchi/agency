import { linesOf } from './chartLines'

describe('the lines of the chart', () => {
  it('go on past a row while its level has another child below, and end at the last', () => {
    // top > (a > a1), b
    expect(linesOf([0, 1, 2, 1])).toEqual([[], [0], [0], []])
  })

  it('end with the branch they are of: a new top row takes nothing of the one above it', () => {
    expect(linesOf([0, 1, 0, 1])).toEqual([[], [], [], []])
  })

  it('pass a deeper branch on every level that goes on', () => {
    // top > a > (a1 > deep, a2), b
    expect(linesOf([0, 1, 2, 3, 2, 1])).toEqual([[], [0], [0, 1], [0, 1], [0], []])
  })

  it('are none for no rows', () => {
    expect(linesOf([])).toEqual([])
  })
})
