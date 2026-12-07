import { render, screen } from '@testing-library/react'
import type { EvaluationSummary } from '../api/evaluationApi'
import { I18nProvider } from '../i18n'
import { emptyCounts } from '../trends/series'
import { SummaryTiles } from './SummaryTiles'

const summary = (overrides: Partial<EvaluationSummary>): EvaluationSummary => ({ merged: emptyCounts(), mainRedSeconds: 0, longestRedSeconds: 0, reverts: 0, ...overrides })

const costTile = (): { value: string | null | undefined; note: string | null | undefined } => {
  const label = screen.getByText('Cost per merged pull request')
  return { value: label.nextElementSibling?.textContent, note: label.nextElementSibling?.nextElementSibling?.textContent }
}

const draw = (given: EvaluationSummary) => render(<I18nProvider initial="en"><SummaryTiles summary={given} days={14} /></I18nProvider>)

describe('the cost tile', () => {
  it('says the usage is not known when pull requests merged and the node gives no cost', () => {
    draw(summary({ merged: { ...emptyCounts(), feat: 2 } }))
    expect(costTile()).toEqual({ value: '—', note: 'Not known: the team reports no token usage' })
  })

  it('says a revert merged, too: it is a pull request the cost is shared over', () => {
    draw(summary({ reverts: 1 }))
    expect(costTile().note).toBe('Not known: the team reports no token usage')
  })

  it('says none in this period when nothing merged, since there is no pull request to share a cost over', () => {
    draw(summary({}))
    expect(costTile()).toEqual({ value: '—', note: 'None in this period' })
  })

  it('gives a cost, and a cost of 0 as $0, when the node gives one', () => {
    draw(summary({ merged: { ...emptyCounts(), feat: 2 }, costPerMergedPrUsd: 0 }))
    expect(costTile().value).toBe('$0.00')
    expect(costTile().note).toBe('API-priced estimate')
  })
})
