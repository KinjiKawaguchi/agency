import { lazy, Suspense } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import type { GoalAddingProps } from './GoalForms'
import '@/i18n/areas/unitGoalAdd'

const AddGoalDialog = lazy(() => import('./GoalForms').then((module) => ({ default: module.AddGoalDialog })))

/** Whether the dialog is open is kept by the tab, which does not draw itself another way under an open one. */
interface Props extends GoalAddingProps {
  isOpen: boolean
  onOpen: () => void
  onClose: () => void
}

/** The way to a target from a unit whose tab shows its targets already. */
export function AddGoal({ isOpen, onOpen, onClose, ...props }: Props) {
  const { t } = useI18n()
  return (
    <>
      <PlainButton look="outline" onClick={onOpen}><Icon name="add" />{t.unitGoalAdd.add}</PlainButton>
      {isOpen ? <Suspense fallback={null}><AddGoalDialog {...props} onClose={onClose} /></Suspense> : null}
    </>
  )
}
