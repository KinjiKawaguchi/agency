// @vitest-environment jsdom
import { render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import type { AgentPlanReading } from '../model/useAgentPlan'
import { PlanBody } from './PlanBody'

const ready = (over: Partial<Extract<AgentPlanReading, { status: 'ready' }>>): AgentPlanReading => ({ status: 'ready', progress: { done: 0, total: 0 }, plans: [], isWhole: true, failed: undefined, ...over })
const show = (reading: AgentPlanReading) =>
  render(
    <I18nProvider initial="en">
      <PlanBody reading={reading} />
    </I18nProvider>,
  )

describe('what stands under the heading of a timeline', () => {
  it('says there is no work plan when every team answered with none', () => {
    show(ready({}))
    expect(screen.getByText('No work plan')).toBeInTheDocument()
  })

  it('says a failure, and not that there is no plan, when a team was not read', () => {
    show(ready({ isWhole: false, failed: { why: 'down', retry: () => undefined } }))
    expect(screen.getByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('No work plan')).not.toBeInTheDocument()
  })
})
