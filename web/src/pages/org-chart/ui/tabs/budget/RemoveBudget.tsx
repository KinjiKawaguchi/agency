import '@/i18n/areas/unitBudgetEditor'
import { useMutation } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { BudgetFailure } from './BudgetFailure'
import { budgetChangeCalls, type BudgetChangeAnswer } from './budgetChanges'

interface Props extends Pick<TabProps, 'org' | 'unit'> {
  /** A change of this budget already waits for the root key: another is not asked until it is signed. */
  isWaiting: boolean
  onComplete: (answer: BudgetChangeAnswer, value: 'clear') => void
}

/** Takes the unit's weekly budget off (a change the root key signs), beside the amount it takes off. A refusal for the viewer (403, 404) leaves it disabled, as the sheet does. */
export function RemoveBudget({ org, unit, isWaiting, onComplete }: Props) {
  const { t } = useI18n()
  const api = useApi()
  const mutation = useMutation({
    mutationFn: () => api.calls(budgetChangeCalls).clear(org, unit),
    onSuccess: (answer) => onComplete(answer, 'clear'),
    retry: false,
  })
  const isRefused = mutation.error instanceof ApiError && (mutation.error.status === 403 || mutation.error.status === 404)
  return (
    <>
      <Button variant="ghost" size="lg" disabled={isWaiting || mutation.isPending || isRefused} onClick={() => mutation.mutate()}>{t.unitBudgetEditor.removeBudget}</Button>
      <BudgetFailure error={mutation.error} />
    </>
  )
}
