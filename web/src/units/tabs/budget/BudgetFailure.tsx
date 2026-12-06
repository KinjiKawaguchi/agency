import '../../../i18n/areas/unitBudgetEditor'
import { ApiError } from '../../../api/errors'
import { writeFailureTail } from '../../../api/writeFailure'
import { useI18n } from '../../../i18n'

/** What a failed write of the budget says: that the node is busy (503), or the failure in our words with the node's reason where it is the content. Nothing for no failure. */
export function BudgetFailure({ error }: { error: Error | null }) {
  const { t } = useI18n()
  if (error === null) return null
  if (error instanceof ApiError && error.status === 503) return <p role="status" className="muted">{t.unitBudgetEditor.budgetBusy}</p>
  return <p role="alert">{writeFailureTail(t, error)}</p>
}
