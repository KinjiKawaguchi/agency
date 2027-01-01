import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import { I18nProvider } from '@/i18n'
import type { Numbers } from './GoalCard'
import { NewTarget } from './NewTarget'
import type { TargetSend } from './useTargetRequest'

const activation: Kpi = { id: 'activation', label: 'Activation', kind: 'product', goodWhen: 'higher', unit: 'percent' }
const leadTime: Kpi = { id: 'lead-time', label: 'Lead time', kind: 'product', unit: 'seconds', goodWhen: 'lower' }
const request = { send: vi.fn(), reset: vi.fn(), isPending: false, isLocked: false, error: null } as unknown as TargetSend

function write(kpi: Kpi, values: readonly number[]) {
  const points = values.map((value, index) => ({ date: `2026-11-2${index}`, value }))
  const numbers: Numbers = { state: 'ready', outcomes: { org: 'acme', days: 90, from: '2026-08-27', until: '2026-11-24', generatedAt: '2026-11-24T10:00:00Z', series: [{ kpi, points }] } }
  render(<I18nProvider initial="en"><NewTarget kpi={kpi} numbers={numbers} request={request} onBack={() => undefined} /></I18nProvider>)
}
const line = () => document.querySelector('.kpi-trend-target')
const value = () => screen.getByLabelText('Target')

describe('the line of the typed value on the course of the number', () => {
  it('follows what is typed, and goes when the field is empty again', async () => {
    const user = userEvent.setup()
    write(activation, [40, 44])
    expect(line()).toBeNull()
    await user.type(value(), '60')
    expect(screen.getByText('Target 60%')).toBeInTheDocument()
    expect(line()).toHaveAttribute('d', 'M0 0.00H100')
    await user.type(value(), '{backspace}')
    expect(screen.getByText('Target 6%')).toBeInTheDocument()
    await user.clear(value())
    expect(line()).toBeNull()
  })

  it.each(['-', '4x', '4.50'])('is not there while the text is no value a target can have: %j', async (typed) => {
    write(activation, [40, 44])
    await userEvent.type(value(), typed)
    expect(line()).toBeNull()
  })

  it('stands at the length of a duration, written as the chart writes one', async () => {
    write(leadTime, [172_800, 259_200])
    await userEvent.type(value(), '1d')
    expect(document.querySelector('.kpi-trend-name')).toHaveTextContent('Target 24h')
  })

  it('stays while the day is not written yet: the value alone is drawn', async () => {
    const user = userEvent.setup()
    write(activation, [40, 44])
    await user.type(value(), '60')
    await user.clear(screen.getByLabelText('Deadline'))
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled()
    expect(line()).not.toBeNull()
  })
})
