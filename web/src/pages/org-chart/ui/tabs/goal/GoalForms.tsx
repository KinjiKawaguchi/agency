// The forms that ask the node for a change of a target: a new one over a tab that shows targets already, a new one in the place of the targets of a unit that has none, and the sheet of a
// unit's own target. The tab fetches them from here alone, so that they are one file and what they share is not weighed as a file of its own.
import { useState } from 'react'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { PlainDialog } from '@/shared/ui/plain-dialog'
import type { Numbers } from './GoalCard'
import { GoalMaker } from './GoalMaker'
import type { TargetChangeAnswer, TargetRequest } from './targetChanges'
import { useTargetRequest } from './useTargetRequest'
import '@/i18n/areas/unitGoalAdd'

export { default as TargetSheet } from './TargetSheet'

export interface GoalAddingProps {
  org: string
  unit: string
  /** The numbers a target can be set for. */
  kpis: readonly Kpi[]
  numbers: Numbers
  onComplete: (answer: TargetChangeAnswer, request: TargetRequest) => void
}

/** The way to one more target, over the tab. As the sheet of a target does, it goes on Escape also while the node has not answered; its button to close waits for the answer. */
export function AddGoalDialog({ org, unit, kpis, numbers, onClose, onComplete }: GoalAddingProps & { onClose: () => void }) {
  const { t } = useI18n()
  const text = t.unitGoalAdd
  const request = useTargetRequest(org, unit, (answer, sent) => {
    onComplete(answer, sent)
    onClose()
  })
  return (
    <PlainDialog title={text.add} size="wide" end={<IconButton icon="close" label={text.close} onClick={onClose} disabled={request.isPending} />} onLeave={onClose}>
      <GoalMaker org={org} kpis={kpis} numbers={numbers} request={request} />
    </PlainDialog>
  )
}

/** How the targets of a unit with none begin: the way to the first one stands where they will be. */
export function GoalStart({ org, unit, kpis, numbers, onComplete }: GoalAddingProps) {
  const { t } = useI18n()
  // Each target sent starts the two steps afresh.
  const [sent, setSent] = useState(0) // stand-in-ok(device): how many targets this screen has sent, which the node does not say
  const request = useTargetRequest(org, unit, (answer, made) => {
    setSent((count) => count + 1)
    onComplete(answer, made)
  })
  return (
    <section className="goal-start">
      <header>
        <Icon name="target" />
        <h2>{t.unitGoalAdd.start}</h2>
      </header>
      <GoalMaker key={sent} org={org} kpis={kpis} numbers={numbers} request={request} />
    </section>
  )
}
