import { render, screen } from '@testing-library/react'
import { Gauge } from './Gauge'

const gauge = (over: Partial<Parameters<typeof Gauge>[0]> = {}) =>
  render(<Gauge label="Spent" value={30} end={120} startLabel="0" endLabel="Budget $120 (100%)" {...over} />)
const fill = (): HTMLElement => screen.getByRole('meter').querySelector('i') as HTMLElement

describe('a gauge', () => {
  it('shows its whole: the fill is the share of the end, and the ends are named under the frame', () => {
    gauge()
    expect(screen.getByRole('meter', { name: 'Spent' })).toHaveAttribute('aria-valuemax', '120')
    expect(fill().style.width).toBe('25%')
    expect(screen.getByText('0')).toBeInTheDocument()
    expect(screen.getByText('Budget $120 (100%)')).toBeInTheDocument()
  })

  it('fills the frame and no more for a value past the end, and not at all for one below 0 or an end of 0', () => {
    gauge({ value: 500 })
    expect(fill().style.width).toBe('100%')
    gauge({ value: -5 })
    expect(screen.getAllByRole('meter')[1]?.querySelector('i')?.style.width).toBe('0%')
    gauge({ value: 5, end: 0 })
    expect(screen.getAllByRole('meter')[2]?.querySelector('i')?.style.width).toBe('0%')
    gauge({ value: Number.NaN })
    expect(screen.getAllByRole('meter')[3]?.querySelector('i')?.style.width).toBe('0%')
  })

  it('names a limit above its line, where the line is', () => {
    gauge({ limit: { at: 90, label: 'Budget' } })
    expect(screen.getByText('Budget').style.left).toBe('75%')
    expect(screen.getByRole('meter').querySelector('.limit')).toHaveStyle({ left: '75%' })
  })

  it('names a limit at its right end once, above, and leaves the end word out', () => {
    gauge({ value: 30, end: 120, limit: { at: 120, label: 'Budget $120 (100%)' } })
    expect(screen.getAllByText('Budget $120 (100%)')).toHaveLength(1)
    expect(screen.getByText('0')).toBeInTheDocument()
  })

  it('names a limit short of the end above and the end under, as they are two places', () => {
    gauge({ value: 30, end: 120, endLabel: 'Spent $150', limit: { at: 100, label: 'Budget $100' } })
    expect(screen.getByText('Budget $100')).toBeInTheDocument()
    expect(screen.getByText('Spent $150')).toBeInTheDocument()
  })

  it('has no line when there is no limit', () => {
    gauge()
    expect(screen.getByRole('meter').querySelector('.limit')).toBeNull()
  })
})

describe('budget and subscription gauges', () => {
  it('fills only the used portion beyond the limit with caution, on the same scale', () => {
    gauge({ value: 90, end: 100, limit: { at: 80, label: 'Threshold', caution: true } })
    expect(screen.getByRole('meter').querySelector('.gauge-caution')).toHaveStyle({ left: '80%', width: '10%' })
    expect(screen.getByText('Threshold')).toHaveAttribute('data-align', 'right')
    expect(screen.getByText('Threshold')).toHaveAttribute('data-caution', 'true')
  })
  it.each([[20, 'left'], [50, 'center'], [80, 'right']])('aligns a label at %s percent toward its available space', (at, align) => {
    gauge({ value: 10, end: 100, limit: { at: Number(at), label: 'Limit', caution: true } })
    expect(screen.getByText('Limit')).toHaveAttribute('data-align', align)
    expect(screen.getByRole('meter').querySelector('.gauge-caution')).toBeNull()
  })
  it('keeps ordinary limits neutral and shows an over-budget frame at the amount spent', () => {
    gauge({ value: 120, end: 120, limit: { at: 60, label: 'Budget', caution: true } })
    expect(screen.getByRole('meter').querySelector('.gauge-caution')).toHaveStyle({ left: '50%', width: '50%' })
  })
})

// The label keeps the actual overage; a meter's numeric value must stay inside its frame.
it('keeps meter values within their range for overspend and zero totals', () => {
  gauge({ value: 120, end: 100 })
  expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow', '100')
  gauge({ value: 0, end: 0 })
  expect(screen.getAllByRole('meter')[1]).toHaveAttribute('aria-valuemax', '1')
  expect(screen.getAllByRole('meter')[1]).toHaveAttribute('aria-valuenow', '0')
})

it('says the value as it is, not a fraction worked out from the percentage', () => {
  gauge({ value: 1, end: 3 })
  expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow', '1')
})
