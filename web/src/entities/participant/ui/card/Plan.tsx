import type { MouseEvent } from 'react'
import { PlanBody, PlanProgress, type AgentPlanReading } from '@/entities/timeline/@x/participant'
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'

interface PlanProps {
  reading: AgentPlanReading
  onLeave: () => void
}

/** What an agent plans, does and did in the last day. Nothing while it is read, as the card says that itself, nor where the node does not give it. */
export function Plan({ reading, onLeave }: PlanProps) {
  const { t } = useI18n()
  if (reading.status === 'hidden' || reading.status === 'loading') return null
  if (reading.status === 'ready' && reading.plans.length === 0 && reading.failed === undefined) return <p>{t.timeline.noPlan}</p>
  // A step can have a way to its request, which leads off the card as the card's own ways do.
  const press = (event: MouseEvent) => {
    if (event.target instanceof Element && event.target.closest('a') !== null) onLeave()
  }
  return (
    <section onClick={press}>
      <h3>
        {t.timeline.title}
        {reading.status === 'ready' ? <PlanProgress progress={reading.progress} /> : null}
      </h3>
      <PlanBody reading={reading} />
    </section>
  )
}
