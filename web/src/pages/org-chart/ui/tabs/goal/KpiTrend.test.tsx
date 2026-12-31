import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { KpiSeries } from '@/api/outcomesApi'
import { I18nProvider } from '@/i18n'
import { KpiTrend } from './KpiTrend'

const series: KpiSeries = {
  kpi: { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent' },
  points: [{ date: '2026-11-17', value: 40 }, { date: '2026-11-20', value: 42 }, { date: '2026-11-24', value: 44 }],
}
const show = (target?: number) => render(<I18nProvider initial="en"><KpiTrend series={series} target={target} /></I18nProvider>)
const plot = () => screen.getByRole('group', { name: 'Activation, over the period' })
const tip = () => document.querySelector('.kpi-trend-tip')

it('draws the target as a line across with its number, and makes room for it on the axis', () => {
  show(60)
  expect(screen.getByText('Target 60%')).toBeInTheDocument()
  expect(document.querySelector('.kpi-trend-target')).toHaveAttribute('d', 'M0 0.00H100')
  expect(screen.getByText('Target 60%'), 'a line at the top has no room over it').toHaveClass('under')
})

it('has no line across where no target is given', () => {
  show()
  expect(screen.queryByText(/^Target/)).not.toBeInTheDocument()
  expect(document.querySelector('.kpi-trend-target')).toBeNull()
})

it('draws distinct points for nearby large currency readings', () => {
  const points = [{ date: '2026-12-01', value: 1_000_000_000_001 }, { date: '2026-12-02', value: 1_000_000_000_002 }]
  const revenue: KpiSeries = { kpi: { id: 'revenue', label: 'Monthly revenue', kind: 'product', unit: 'money', currency: 'JPY' }, points }
  render(<I18nProvider initial="en"><KpiTrend series={revenue} /></I18nProvider>)
  expect(screen.getByRole('img', { name: 'Dec 2: ¥1,000,000,000,002' })).toBeInTheDocument()
  const line = document.querySelector('.kpi-trend-line')?.getAttribute('d')
  const positions = /^M0\.00 (\d+\.\d+)L100\.00 (\d+\.\d+)$/.exec(line ?? '')
  expect(positions).not.toBeNull()
  expect(Number(positions?.[1])).toBeGreaterThan(Number(positions?.[2]))
})

it('tells the number of the day that is nearest to the pointer, and nothing once it has left', () => {
  show()
  vi.spyOn(plot(), 'getBoundingClientRect').mockReturnValue(new DOMRect(100, 0, 200, 100))
  expect(tip()).toBeNull()
  fireEvent.pointerMove(plot(), { clientX: 190 })
  expect(tip()).toHaveTextContent('42%Nov 20')
  fireEvent.pointerMove(plot(), { clientX: 299 })
  expect(tip()).toHaveTextContent('44%Nov 24')
  fireEvent.pointerLeave(plot())
  expect(tip()).toBeNull()
})

it('is one stop of the Tab key at the newest day, and the arrow keys tell the days before it', async () => {
  const user = userEvent.setup()
  show()
  await user.tab()
  expect(screen.getByRole('img', { name: 'Nov 24: 44%' })).toHaveFocus()
  await user.keyboard('{ArrowLeft}')
  expect(screen.getByRole('img', { name: 'Nov 20: 42%' })).toHaveFocus()
  expect(tip()).toHaveTextContent('42%Nov 20')
  await user.tab()
  expect(document.body).toHaveFocus()
  expect(tip()).toBeNull()
})
