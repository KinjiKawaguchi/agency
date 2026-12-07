import { render } from '@testing-library/react'
import type { DayEvaluation, TeamEvaluation as TeamNumbers } from '../api/evaluationApi'
import { I18nProvider } from '../i18n'
import { emptyCounts } from '../trends/series'
import { TeamEvaluation } from './TeamEvaluation'

const withCost = (date: string, merged: number): DayEvaluation => ({ date, merged: { ...emptyCounts(), fix: merged }, reverts: 0, mainRedSeconds: 0, costUsd: 3, prLeadSeconds: [], issueLeadSeconds: [] })
const withoutCost = (date: string, merged: number): DayEvaluation => {
  const { costUsd: _cost, ...rest } = withCost(date, merged)
  return rest
}

const numbers = (byDay: DayEvaluation[]): TeamNumbers => ({ team: 'app', from: '2026-11-24', until: '2026-11-26', summary: { merged: emptyCounts(), mainRedSeconds: 0, longestRedSeconds: 0, reverts: 0 }, byDay })

/** What the cost chart says for each of its days, from the names of its cells. */
const costCells = (container: HTMLElement): string[] => {
  const chart = Array.from(container.querySelectorAll('.ev-chart')).find((one) => one.textContent?.includes('Cost per merged pull request'))
  return Array.from(chart?.querySelectorAll('.ev-cell') ?? []).map((cell) => cell.getAttribute('aria-label') ?? '')
}

const draw = (byDay: DayEvaluation[]) => render(<I18nProvider initial="en"><TeamEvaluation label="App" numbers={numbers(byDay)} days={3} /></I18nProvider>)

describe('the cost line of a team', () => {
  it('says "not known" in place of the chart for a team with merges and no usage: no axis of dollars that reads as a cost of 0', () => {
    const { container } = draw([withoutCost('2026-11-25', 2)])
    const card = Array.from(container.querySelectorAll('.card')).find((one) => one.querySelector('.card-head')?.textContent?.includes('Cost per merged pull request'))
    expect(card?.textContent).toContain('Not known: the team reports no token usage')
    expect(card?.querySelector('.ev-chart')).toBeNull()
    expect(card?.textContent).not.toContain('$')
    expect(costCells(container)).toEqual([])
  })

  it('says it in Japanese', () => {
    const { container } = render(<I18nProvider initial="ja"><TeamEvaluation label="App" numbers={numbers([withoutCost('2026-11-25', 2)])} days={3} /></I18nProvider>)
    const card = Array.from(container.querySelectorAll('.card')).find((one) => one.querySelector('.card-head')?.textContent?.includes('マージ 1 件あたりの費用'))
    expect(card?.textContent).toContain('不明: このチームはトークンの使用量を報告していません')
    expect(card?.querySelector('.ev-chart')).toBeNull()
  })

  it('says "No data" for a team with usage whose days merged nothing: its cost is known, there is only no pull request to share it over', () => {
    const { container } = draw([withCost('2026-11-24', 0), withCost('2026-11-25', 0), withCost('2026-11-26', 0)])
    const cells = costCells(container)
    expect(cells.length).toBe(3)
    expect(cells.every((cell) => cell.includes('No data') && !cell.includes('Not known'))).toBe(true)
  })

  it('says "No data", not "not known", for a team with no usage and nothing merged: there is nothing to say a cost of', () => {
    const { container } = draw([withoutCost('2026-11-25', 0)])
    expect(costCells(container).every((cell) => cell.includes('No data') && !cell.includes('Not known'))).toBe(true)
  })
})
