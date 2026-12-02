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

  it('has no line when there is no limit', () => {
    gauge()
    expect(screen.getByRole('meter').querySelector('.limit')).toBeNull()
  })
})
