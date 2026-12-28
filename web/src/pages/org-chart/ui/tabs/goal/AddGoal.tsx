import { lazy, Suspense, useState } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import type { GoalAddingProps } from './GoalForms'
import '@/i18n/areas/unitGoalAdd'

const AddGoalDialog = lazy(() => import('./GoalForms').then((module) => ({ default: module.AddGoalDialog })))

/** The way to a target from a unit whose tab shows its targets already. */
export function AddGoal(props: GoalAddingProps) {
  const { t } = useI18n()
  const [isOpen, setIsOpen] = useState(false)
  return (
    <>
      <PlainButton look="outline" onClick={() => setIsOpen(true)}><Icon name="add" />{t.unitGoalAdd.add}</PlainButton>
      {isOpen ? <Suspense fallback={null}><AddGoalDialog {...props} onClose={() => setIsOpen(false)} /></Suspense> : null}
    </>
  )
}
