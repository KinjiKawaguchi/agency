import { describe, expect, test } from 'vitest'
import sample from '../../../testdata/kpi-value-texts.json' with { type: 'json' }
import type { KpiInfo } from '../api/outcomesApi'
import { durationUnits as en } from '../i18n/en/durationUnits'
import { durationUnits as ja } from '../i18n/ja/durationUnits'
import { formatKpiValue } from '../pages/org-chart/ui/tabs/results/format'

/**
 * The text of a KPI's number for the same number on every client: `testdata/kpi-value-texts.json` is the table the Apple app's tests read too. It was made by running `formatKpiValue` on each
 * case, so this client is the reference: a change of what it writes for a case fails here, and the table is then changed with the Apple app's code in the same pull request.
 */
interface Case { name: string; unit: KpiInfo['unit']; currency?: string; value: number; locale: 'en' | 'ja'; text: string }
const table = sample as { durationUnits: { en: typeof en; ja: typeof ja }; cases: Case[] }

describe('the table of KPI number texts', () => {
  test('has its duration words the same as the catalogs', () => {
    expect(table.durationUnits).toEqual({ en, ja })
  })

  test('has a case for every unit and each locale, and no case twice', () => {
    expect(new Set(table.cases.map((entry) => entry.unit))).toEqual(new Set(['money', 'percent', 'ratio', 'seconds', 'count', 'unknown']))
    expect(new Set(table.cases.map((entry) => entry.locale))).toEqual(new Set(['en', 'ja']))
    const keys = table.cases.map((entry) => `${entry.locale}/${entry.name}`)
    expect(new Set(keys).size).toBe(keys.length)
  })

  test.each(table.cases.map((entry) => [`${entry.locale}: ${entry.name}`, entry] as const))('%s is written as the table says', (_name, entry) => {
    const kpi = { id: 'k', label: 'k', kind: 'business', unit: entry.unit, ...(entry.currency === undefined ? {} : { currency: entry.currency }), goodWhen: 'higher' } as unknown as KpiInfo
    expect(formatKpiValue(entry.value, kpi, entry.locale, entry.locale === 'en' ? en : ja)).toBe(entry.text)
  })
})
