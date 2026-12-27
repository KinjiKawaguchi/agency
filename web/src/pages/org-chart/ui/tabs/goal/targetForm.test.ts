import type { Kpi } from '../../../../../../../bindings/Kpi'
import { isCalendarDay, valueProblem, valueUnit } from './targetForm'

describe('the value of a target', () => {
  it.each(['0', '7', '41.5', '-3', '-0.5', '0.000001', '123456789012345', '123456789012345.123456', '1.1', '10', '100.25'])('takes %s', (draft) => {
    expect(valueProblem(draft)).toBeUndefined()
  })

  it.each(['41.50', '5.0', '-0.0', '1.10', '0.10', '10.100'])('says a figure that ends in a zero after the dot has its own hint: %s', (draft) => {
    expect(valueProblem(draft)).toBe('trailingZero')
  })

  it.each(['', ' ', '01', '00', '1.', '.5', '-', '-0', '--1', '+3', '1e3', '1,5', '1 000', 'NaN', 'Infinity', '1234567890123456', '0.0000001', '12.1234567', '4.5 ', ' 4.5', '1.2.3', '１２', ' 41.50', 'x41.50', '41.50 '])('refuses %j as of no form it has', (draft) => {
    expect(valueProblem(draft)).toBe('form')
  })

  it('counts 15 integer digits and 6 fraction digits as the most', () => {
    expect(valueProblem('999999999999999.999999')).toBeUndefined()
    expect(valueProblem('1000000000000000')).toBe('form')
    expect(valueProblem('1.0000001')).toBe('form')
    expect(valueProblem('1.000001')).toBeUndefined()
  })
})

describe('the day of a target', () => {
  it.each(['2027-03-31', '2020-01-01', '2024-02-29', '2027-12-31', '0001-01-01'])('takes %s, a past day too', (draft) => {
    expect(isCalendarDay(draft)).toBe(true)
  })

  it.each(['', '2027-02-30', '2027-02-29', '2027-13-01', '2027-00-10', '2027-01-00', '2027-04-31', '2027-3-1', '27-03-31', '2027/03/31', '2027-03-31T00:00:00Z', ' 2027-03-31', '2027-03-31 ', 'yesterday', '2027-03-311', 'x2027-03-31', '+2027-03-31'])('refuses %j', (draft) => {
    expect(isCalendarDay(draft)).toBe(false)
  })
})

describe('the unit a value is written in', () => {
  const kpi = (extra: Record<string, string>): Kpi => ({ id: 'k', label: 'K', kind: 'product', goodWhen: 'higher', ...extra } as Kpi)

  it('is what the definition gives: a percent sign, a times sign, the currency code, the hint for a duration', () => {
    expect(valueUnit(kpi({ unit: 'percent' }), 'seconds')).toBe('%')
    expect(valueUnit(kpi({ unit: 'ratio' }), 'seconds')).toBe('×')
    expect(valueUnit(kpi({ unit: 'money', currency: 'JPY' }), 'seconds')).toBe('JPY')
    expect(valueUnit(kpi({ unit: 'seconds' }), '秒')).toBe('秒')
  })

  it('is none for a count, for money with no currency, and for a unit this client does not know', () => {
    expect(valueUnit(kpi({ unit: 'count' }), 'seconds')).toBeUndefined()
    expect(valueUnit(kpi({ unit: 'money' }), 'seconds')).toBeUndefined()
    expect(valueUnit({ id: 'k', label: 'K', kind: 'product', goodWhen: 'higher' } as unknown as Kpi, 'seconds')).toBeUndefined()
  })
})
