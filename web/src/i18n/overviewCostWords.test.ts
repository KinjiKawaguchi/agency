import './areas/all'
import { catalogOf } from './registry'

// The overview's cost figure says what it leaves out: no team reports usage, or some teams do not (agency#3568).
describe('the words of the overview’s cost figure', () => {
  const en = catalogOf('en').unitState.progress.figures
  const ja = catalogOf('ja').unitState.progress.figures

  it('count the teams left out, and agree with their number: one reports, several report', () => {
    expect(en.costLeftOut(1, 3)).toBe('1 of 3 teams reports no token usage; the figure leaves it out')
    expect(en.costLeftOut(2, 3)).toBe('2 of 3 teams report no token usage; the figure leaves them out')
  })

  it('say in Japanese that no team’s cost is known, and how many teams the figure leaves out', () => {
    expect(ja.costNotKnown).toBe('不明: トークンの使用量を報告しているチームがありません')
    expect(ja.costLeftOut(2, 3)).toBe('3 チーム中 2 チームがトークンの使用量を報告していないため、その費用は含まれていません')
  })
})
