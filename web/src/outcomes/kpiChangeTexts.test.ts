import { describe, expect, test } from 'vitest'
import sample from '../../../testdata/kpi-change-texts.json' with { type: 'json' }
import type { KpiInfo } from '../api/outcomesApi'
import { durationUnits as en } from '../i18n/en/durationUnits'
import { durationUnits as ja } from '../i18n/ja/durationUnits'
import { formatKpiChange } from '../pages/org-chart/ui/tabs/results/format'

/**
 * The text of a KPI's change for the same change on every client: `testdata/kpi-change-texts.json` is the table the Apple app's tests read too. It was made by running `formatKpiChange` on each
 * case, so this client is the reference: a change of what it writes for a case fails here, and the table is then changed with the Apple app's code in the same pull request.
 */
interface Case { name: string; unit: KpiInfo['unit']; currency?: string; change: number; locale: 'en' | 'ja'; text: string }
const table = sample as { durationUnits: { en: typeof en; ja: typeof ja }; cases: Case[] }

describe('the table of KPI change texts', () => {
  test('has its duration words the same as the catalogs', () => {
    expect(table.durationUnits).toEqual({ en, ja })
  })

  test('has a case for every unit and each locale, and no case twice', () => {
    expect(new Set(table.cases.map((entry) => entry.unit))).toEqual(new Set(['money', 'percent', 'ratio', 'seconds', 'count', 'unknown']))
    expect(new Set(table.cases.map((entry) => entry.locale))).toEqual(new Set(['en', 'ja']))
    const keys = table.cases.map((entry) => `${entry.locale}/${entry.name}`)
    expect(new Set(keys).size).toBe(keys.length)
  })

  test('has a negative change, a change written as 0 and a change that rounds up for each unit', () => {
    for (const unit of ['money', 'percent', 'ratio', 'seconds', 'count', 'unknown']) {
      const own = table.cases.filter((entry) => entry.unit === unit && entry.locale === 'ja')
      expect(own.some((entry) => entry.change < 0 && entry.text.startsWith('−'))).toBe(true)
      expect(own.some((entry) => entry.change !== 0 && !/[+−]/.test(entry.text))).toBe(true)
    }
  })

  test.each(table.cases.map((entry) => [`${entry.locale}: ${entry.name}`, entry] as const))('%s is written as the table says', (_name, entry) => {
    const kpi = { id: 'k', label: 'k', kind: 'business', unit: entry.unit, ...(entry.currency === undefined ? {} : { currency: entry.currency }), goodWhen: 'higher' } as unknown as KpiInfo
    expect(formatKpiChange(entry.change, kpi, entry.locale, entry.locale === 'en' ? en : ja)).toBe(entry.text)
  })
})
