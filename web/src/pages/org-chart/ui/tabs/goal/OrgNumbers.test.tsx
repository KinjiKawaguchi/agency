import { readFileSync } from 'node:fs'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, type FetchLike } from '@/api/client'
import { ApiProvider } from '@/api/context'
import type { KpiSeries, Outcomes } from '@/api/outcomesApi'
import { I18nProvider } from '@/i18n'
import type { Locale } from '@/i18n/locale'
import { warmUnitPages } from '@/test/warmPages'
import { OrgNumbers } from './OrgNumbers'

beforeAll(() => warmUnitPages())

const measured: KpiSeries = {
  kpi: { id: 'shipped', label: 'Features shipped', kind: 'delivery', unit: 'count' },
  points: [{ date: '2026-11-22', value: 2 }, { date: '2026-11-24', value: 0 }],
}
const missing: KpiSeries = { kpi: { id: 'lead', label: 'Lead time', kind: 'delivery', unit: 'seconds' }, points: [] }
const answer = (series: KpiSeries[] = [measured, missing], org = 'acme'): Outcomes => ({
  org, days: 3, from: '2026-11-22', until: '2026-11-24', generatedAt: '2026-11-24T12:00:00Z', series,
})
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

function show(fetcher: FetchLike = () => Promise.resolve(json(answer())), locale: Locale = 'en', queryClient = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } }), drawnAbove: ReadonlySet<string> = new Set()) {
  const client = createApiClient(fetcher)
  const view = (org: string) => <QueryClientProvider client={queryClient}><ApiProvider client={client}><I18nProvider initial={locale}><OrgNumbers org={org} drawnAbove={drawnAbove} /></I18nProvider></ApiProvider></QueryClientProvider>
  const result = render(view('acme'))
  return { queryClient, ...result, changeOrg: (org: string) => result.rerender(view(org)) }
}
const KEPT = /^This was read .+\. It cannot be read now\.$/
/** From the bottom up. */
const ticks = () => [...document.querySelectorAll('.kpi-trend-ticks span')].map((tick) => tick.textContent)
const kpi = async (name = 'Features shipped') => within(await screen.findByRole('article', { name }))

it('reads only the chosen org outcomes and labels them as org numbers', async () => {
  const fetcher = vi.fn<FetchLike>(() => Promise.resolve(json(answer())))
  show(fetcher)
  const shown = await kpi()
  expect(shown.getByText('0', { selector: '.kpi-value' })).toBeInTheDocument()
  expect(screen.getByText('These numbers are for the whole org. Numbers for individual units are not available yet.')).toHaveClass('muted', 'unit-goal-scope')
  expect(fetcher).toHaveBeenCalledTimes(1)
  expect(fetcher.mock.calls[0]?.[0].method).toBe('GET')
  expect(fetcher.mock.calls[0]?.[0].url).toContain('/api/orgs/acme/outcomes?days=90')
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
  expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
  expect(screen.queryByText(/Enter a number|Show history|Settings|Cost on the same days/)).not.toBeInTheDocument()
})

it('says on a KPI that its plugin cannot be read, in the words of a plugin panel, and keeps its numbers', async () => {
  show(() => Promise.resolve(json(answer([{ ...measured, unread: true }, missing]))))
  const shown = await kpi()
  expect(shown.getByText('Plugin: Cannot be read')).toBeInTheDocument()
  expect(shown.getByText('0', { selector: '.kpi-value' })).toBeInTheDocument()
  expect((await kpi('Lead time')).queryByText('Plugin: Cannot be read')).not.toBeInTheDocument()
})

it.each([
  ['nothingToCount', 'Plugin: Nothing to count'],
  ['countedElsewhere', 'Plugin: Counted on another node'],
  ['noTeamOrRepository', 'Plugin: Its unit has no team or repository to count'],
  ['sharedRepository', 'Plugin: Not counted, the repository is shared'],
] as const)('says on a KPI why its plugin has no number to take: %s', async (uncounted, words) => {
  show(() => Promise.resolve(json(answer([{ ...measured, uncounted }, missing]))))
  const shown = await kpi()
  expect(shown.getByText(words)).toBeInTheDocument()
  expect(shown.getByText('0', { selector: '.kpi-value' })).toBeInTheDocument()
  expect((await kpi('Lead time')).queryByText(words)).not.toBeInTheDocument()
})

it('leaves out the KPIs that have a card of their own above, and says whose the numbers are only where nothing above has said it', async () => {
  show(undefined, 'en', undefined, new Set(['shipped']))
  await kpi('Lead time')
  expect(screen.queryByRole('article', { name: 'Features shipped' })).not.toBeInTheDocument()
  expect(screen.queryByText(/^These numbers are for the whole org/)).not.toBeInTheDocument()
})

it('is not there, heading and all, when every KPI has a card of its own above', async () => {
  show(undefined, 'en', undefined, new Set(['shipped', 'lead']))
  await waitFor(() => expect(screen.queryByRole('status')).not.toBeInTheDocument())
  expect(screen.queryByRole('heading')).not.toBeInTheDocument()
})

it('keeps a missing number distinct from a real zero and dates the latest number', async () => {
  show()
  const shown = await kpi()
  expect(shown.getByText('0', { selector: '.kpi-value' })).toBeInTheDocument()
  expect(shown.getByText('Last number entered: Nov 24')).toBeInTheDocument()
  const empty = await kpi('Lead time')
  expect(empty.getByText('No number has been entered yet.')).toBeInTheDocument()
  expect(empty.queryByText('0')).not.toBeInTheDocument()
  expect(empty.queryByRole('group')).not.toBeInTheDocument()
})

it('draws a point for each day that has a number, and none, not a zero, for a day without one', async () => {
  show()
  const shown = await kpi()
  const course = within(shown.getByRole('group', { name: 'Features shipped, over the period' }))
  expect(course.getAllByRole('img').map((day) => day.getAttribute('aria-label'))).toEqual(['Nov 22: 2', 'Nov 24: 0'])
  expect(document.querySelector('.kpi-trend-line')).toHaveAttribute('d', 'M0.00 0.00L100.00 100.00')
})

it('shows a before-period number only as dated history, never as a current value', async () => {
  show(() => Promise.resolve(json(answer([{ ...missing, before: { date: '2026-11-21', value: 120 } }]))))
  const shown = await kpi('Lead time')
  expect(shown.getByText('No number in this period.')).toBeInTheDocument()
  expect(shown.getByText('Last number: 2m, Nov 21.')).toBeInTheDocument()
  expect(document.querySelector('.kpi-value')).toBeNull()
  expect(shown.queryByText('No number has been entered yet.')).not.toBeInTheDocument()
  expect(shown.queryByRole('group')).not.toBeInTheDocument()
})

it('draws negative numbers like any other, each with its sign', async () => {
  show(() => Promise.resolve(json(answer([{ ...measured, points: [{ date: '2026-11-22', value: -3 }, { date: '2026-11-24', value: 2 }] }]))))
  const shown = await kpi()
  expect(shown.getByRole('img', { name: 'Nov 22: -3' })).toBeInTheDocument()
  expect(ticks()).toEqual(['-4', '-2', '0', '2'])
  expect(document.querySelector('.kpi-trend-line')).toHaveAttribute('d', 'M0.00 83.33L100.00 0.00')
  expect(shown.getByText('2', { selector: '.kpi-value' })).toBeInTheDocument()
})

it('keeps each KPI currency instead of converting it to dollars', async () => {
  const money = { ...measured, kpi: { ...measured.kpi, unit: 'money' as const, currency: 'JPY' }, points: [{ date: '2026-11-24', value: 1350000 }] }
  show(() => Promise.resolve(json(answer([money]))))
  expect((await kpi()).getByText('¥1,350,000', { selector: '.kpi-value' })).toBeInTheDocument()
})

it.each(['en', 'ja'] as const)('shows only the specified empty state when the org has no KPIs (%s)', async (locale) => {
  show(() => Promise.resolve(json(answer([]))), locale)
  const title = locale === 'en' ? 'This unit has no results yet' : 'このチームの成果は、まだありません'
  expect(await screen.findByText(title)).toBeInTheDocument()
  expect(screen.getAllByRole('heading')).toHaveLength(1)
  expect(document.querySelector('.unit-goal-scope')).toBeNull()
  expect(screen.queryByRole('article')).not.toBeInTheDocument()
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
})

it('keeps the heading and scope while loading without inventing numbers or emptiness', async () => {
  let release!: (response: Response) => void
  show(() => new Promise((resolve) => { release = resolve }))
  expect(screen.getByRole('heading', { name: 'KPIs' })).toBeInTheDocument()
  expect(screen.getByText(/These numbers are for the whole org/)).toBeInTheDocument()
  expect(screen.getByRole('status')).toHaveAttribute('aria-busy', 'true')
  expect(document.querySelector('.skeleton')).not.toBeNull()
  expect(screen.queryByRole('article')).not.toBeInTheDocument()
  expect(screen.queryByText('This unit has no results yet')).not.toBeInTheDocument()
  await act(async () => release(json(answer())))
  await kpi()
})

it('shows the failed read and retries without treating it as no KPIs', async () => {
  const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json({ error: 'The numbers could not be read.' }, 500)).mockImplementation(() => Promise.resolve(json(answer())))
  show(fetcher)
  expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  expect(screen.queryByText('This unit has no results yet')).not.toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await kpi()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
})

it('keeps its numbers when a later read fails, says when they were read, and reads again when asked', async () => {
  const fetcher = vi.fn<FetchLike>().mockImplementationOnce(() => Promise.resolve(json(answer()))).mockResolvedValueOnce(json({ error: 'The node is restarting.' }, 500)).mockImplementation(() => Promise.resolve(json(answer())))
  const { queryClient } = show(fetcher)
  await kpi()
  await act(async () => { await queryClient.refetchQueries({ queryKey: ['outcomes'] }) })
  expect(await screen.findByRole('status')).toHaveTextContent(KEPT)
  expect((await kpi()).getByText('0', { selector: '.kpi-value' })).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await waitFor(() => expect(screen.queryByText(KEPT)).not.toBeInTheDocument())
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
  expect(fetcher).toHaveBeenCalledTimes(3)
})

it('says the same of an answer that had no KPI', async () => {
  const fetcher = vi.fn<FetchLike>().mockImplementationOnce(() => Promise.resolve(json(answer([])))).mockResolvedValue(json({ error: 'The node is restarting.' }, 500))
  const { queryClient } = show(fetcher)
  expect(await screen.findByText('This unit has no results yet')).toBeInTheDocument()
  await act(async () => { await queryClient.refetchQueries({ queryKey: ['outcomes'] }) })
  expect(await screen.findByText(KEPT)).toBeInTheDocument()
  expect(screen.getByText('This unit has no results yet')).toBeInTheDocument()
})

it('asks again by itself while it shows kept numbers, and not once they are read', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  try {
    const fetcher = vi.fn<FetchLike>().mockImplementationOnce(() => Promise.resolve(json(answer()))).mockResolvedValueOnce(json({ error: 'The node is restarting.' }, 500)).mockImplementation(() => Promise.resolve(json(answer())))
    const { queryClient } = show(fetcher)
    await kpi()
    await act(async () => { await queryClient.refetchQueries({ queryKey: ['outcomes'] }) })
    await screen.findByText(KEPT)
    await act(() => vi.advanceTimersByTimeAsync(31_000))
    await waitFor(() => expect(screen.queryByText(KEPT)).not.toBeInTheDocument())
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(fetcher).toHaveBeenCalledTimes(3)
  } finally {
    vi.useRealTimers()
  }
})

it('does not retain the previous org failure after changing orgs', async () => {
  const fetcher = vi.fn<FetchLike>().mockImplementation((request) => Promise.resolve(request.url.includes('/acme/') ? json({ error: 'The node is restarting.' }, 500) : json(answer([{ ...measured, kpi: { ...measured.kpi, label: 'Other org numbers' } }], 'other'))))
  const { changeOrg, queryClient } = show(fetcher)
  expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  queryClient.setQueryData(['outcomes', 'other', 90], answer([{ ...measured, kpi: { ...measured.kpi, label: 'Other org numbers' } }], 'other'))
  changeOrg('other')
  await kpi('Other org numbers')
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  expect(fetcher).toHaveBeenCalledTimes(1)
})

it('removes one org numbers while the next org is still loading', async () => {
  let release!: (response: Response) => void
  const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json(answer())).mockImplementation(() => new Promise((resolve) => { release = resolve }))
  const { changeOrg } = show(fetcher)
  await kpi()
  changeOrg('other')
  await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
  expect(screen.getByRole('status')).toBeInTheDocument()
  await act(async () => release(json(answer([], 'other'))))
  expect(await screen.findByText('This unit has no results yet')).toBeInTheDocument()
})

it('uses the approved Japanese scope sentence and the mock missing-number words', async () => {
  show(undefined, 'ja')
  await kpi()
  expect(screen.getByText('組織全体の数字です。チームごとの数字は、まだありません。')).toHaveClass('muted', 'unit-goal-scope')
  expect(screen.getByText('数字は、まだ入っていません。')).toBeInTheDocument()
})


it('scales the course to its own numbers, with whole ticks for what is counted whole', async () => {
  const series = { ...measured, points: [{ date: '2026-11-22', value: 7 }, { date: '2026-11-24', value: 3 }] }
  show(() => Promise.resolve(json(answer([series]))))
  await kpi()
  expect(ticks()).toEqual(['3', '4', '5', '6', '7'])
  expect(document.querySelector('.kpi-trend-line')).toHaveAttribute('d', 'M0.00 0.00L100.00 100.00')
})

it.each([
  ['en', ['¥1M', '¥1.5M']],
  ['ja', ['￥100万', '￥150万']],
] as const)('labels the axis in the KPI currency and compact locale format (%s)', async (locale, labels) => {
  const money = { ...measured, kpi: { ...measured.kpi, unit: 'money' as const, currency: 'JPY' }, points: [{ date: '2026-11-24', value: 1350000 }] }
  show(() => Promise.resolve(json(answer([money]))), locale)
  await kpi()
  expect(ticks()).toEqual(labels)
})

describe('which way is better and how a KPI moved from its baseline', () => {
  const moved = (goodWhen: 'higher' | 'lower' | undefined, before: number, latest: number): KpiSeries => ({
    kpi: { ...measured.kpi, ...(goodWhen === undefined ? {} : { goodWhen }) },
    before: { date: '2026-11-20', value: before },
    points: [{ date: '2026-11-24', value: latest }],
  })
  const movement = () => document.querySelector('.kpi-move')

  it.each([
    ['higher', 2, 5, 'Higher is better.', 'Rose +3 since Nov 20 (2).better', 'is-better'],
    ['higher', 5, 2, 'Higher is better.', 'Fell −3 since Nov 20 (5).worse', 'is-worse'],
    ['lower', 2, 5, 'Lower is better.', 'Rose +3 since Nov 20 (2).worse', 'is-worse'],
    ['lower', 5, 2, 'Lower is better.', 'Fell −3 since Nov 20 (5).better', 'is-better'],
  ] as const)('says %s is better and, from %s to %s, the movement and whether it is better or worse', async (goodWhen, before, latest, way, says, quality) => {
    show(() => Promise.resolve(json(answer([moved(goodWhen, before, latest)]))))
    const shown = await kpi()
    expect(shown.getByText(way)).toHaveClass('muted')
    expect(movement()).toHaveTextContent(says)
    expect(movement()).toHaveClass(quality)
  })

  it.each([
    [4, 4],
    [4, 4.0001],
  ])('says a number that is unchanged as it is written (%s to %s) without better or worse', async (before, latest) => {
    show(() => Promise.resolve(json(answer([moved('higher', before, latest)]))))
    await kpi()
    expect(movement()).toHaveTextContent('Unchanged since Nov 20 (4).')
    expect(movement()?.className).toBe('kpi-move')
    expect(document.querySelector('.kpi-quality')).toBeNull()
  })

  it('says the movement but neither way nor better or worse when the node does not say which way is better', async () => {
    show(() => Promise.resolve(json(answer([moved(undefined, 2, 5)]))))
    const shown = await kpi()
    expect(movement()).toHaveTextContent('Rose +3 since Nov 20 (2).')
    expect(movement()?.className).toBe('kpi-move')
    expect(shown.queryByText(/is better\.$/)).not.toBeInTheDocument()
    expect(document.querySelector('.kpi-quality')).toBeNull()
  })

  it('says no movement without a baseline, or without a number in the period', async () => {
    show(() => Promise.resolve(json(answer([{ ...measured, kpi: { ...measured.kpi, goodWhen: 'higher' } }]))))
    expect(await (await kpi()).findByText('Higher is better.')).toBeInTheDocument()
    expect(movement()).toBeNull()
    cleanup()
    show(() => Promise.resolve(json(answer([{ ...moved('higher', 2, 5), points: [] }]))))
    await kpi()
    expect(movement()).toBeNull()
  })

  // The whole text of the line: the direction is said by the word, so the change has no sign, and no space stands beside a particle.
  it.each([
    [5, 2, '11月20日の5から3下がった。良い方'],
    [2, 5, '11月20日の2から3上がった。悪い方'],
    [4, 4, '11月20日の4から変わっていません。'],
  ])('says them in Japanese, as one sentence (%s to %s)', async (before, latest, says) => {
    show(() => Promise.resolve(json(answer([moved('lower', before, latest)]))), 'ja')
    const shown = await kpi()
    expect(shown.getByText('低いほうが良い指標です。')).toBeInTheDocument()
    expect(movement()?.textContent).toBe(says)
  })
})

it('moves the word of better or worse to the next line whole', () => {
  expect(readFileSync('src/pages/org-chart/ui/tabs/goal/goal.css', 'utf8')).toMatch(/\.kpi-quality, \.unit-goal-quality \{[^}]*white-space: nowrap/)
})
