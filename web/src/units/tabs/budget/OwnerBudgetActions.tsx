import '../../../i18n/areas/unitBudgetEditor'
import { lazy, Suspense, useEffect, useRef, useState, type ReactNode } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { TabProps } from '..'
import type { Me, UnitBudgets } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { meQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { completeOf } from '../../../reading/reading'
import { useReadDetail } from '../../../reading/useRead'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import type { BudgetControls } from './BudgetActions'
import { RemoveBudget } from './RemoveBudget'
import { BudgetExceeded, exceededBudgets, type ExceededBudget } from './BudgetExceeded'
import type { BudgetChangeAnswer } from './budgetChanges'

const BudgetSheet = lazy(() => import('./BudgetSheet'))

export default function OwnerBudgetActions({ children, ...props }: TabProps & { budgets: UnitBudgets; children: (controls: BudgetControls) => ReactNode }) {
  const { t, fmt, locale } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  const { reading, readAt } = useReadDetail(meQuery(api))
  const [open, setOpen] = useState(false)
  const [receipt, setReceipt] = useState<{ answer: BudgetChangeAnswer; value: number | 'clear'; readAt: number; exceeded: ExceededBudget[] }>()
  const held = heldBudgets(completeOf(reading), props.org, props.unit)
  const waiting = (held !== undefined && held.length > 0) || (receipt?.answer.kind === 'held' && readAt <= receipt.readAt)
  const wasWaiting = useRef(waiting)
  useEffect(() => {
    if (wasWaiting.current && !waiting) {
      void client.invalidateQueries({ queryKey: ['unit-budgets', props.org] })
      void client.invalidateQueries({ queryKey: ['org-chart', props.org] })
    }
    wasWaiting.current = waiting
  }, [waiting, client, props.org])
  const cap = props.budgets.units.find(one => one.unit === props.unit)?.capUsd
  const completed = (answer: BudgetChangeAnswer, value: number | 'clear') => {
    setReceipt({ answer, value, readAt, exceeded: exceededBudgets(props.chart, props.budgets, props.unit, value, answer.data.exceeded) })
    setOpen(false)
    void client.invalidateQueries({ queryKey: ['me'] })
    if (answer.kind === 'changed') {
      void client.invalidateQueries({ queryKey: ['unit-budgets', props.org] })
      void client.invalidateQueries({ queryKey: ['org-chart', props.org] })
    }
  }
  const money = (amount: number) => `$${fmt.integer(amount)}`
  const notices = held !== undefined && held.length > 0 ? held.map(one => ({ id: one.id, value: one.kind === 'clearUnitBudget' ? 'clear' as const : one.weeklyBudgetUsd }))
    : waiting && receipt !== undefined ? [{ id: 'received', value: receipt.value }] : []
  const heading = <div className="budget-actions">
    {notices.map(one => <div className="budget-waiting budget-notice" role="status" key={one.id}>
      <p>{one.value === 'clear' ? t.unitBudgetEditor.budgetRemoving : one.value === undefined ? t.unitBudgetEditor.waitingSignature : t.unitBudgetEditor.budgetSetting(money(one.value))}{locale === 'ja' ? '' : ' '}{cap === undefined ? t.unitBudgetEditor.budgetStaysUnset : t.unitBudgetEditor.budgetStays(money(cap))}</p>
      <p>{t.unitBudgetEditor.budgetInInbox}</p>
    </div>)}
    {receipt !== undefined && (waiting || receipt.answer.kind === 'changed') ? <BudgetExceeded rows={receipt.exceeded} held={receipt.answer.kind === 'held'} /> : null}
    <button className="btn" onClick={() => setOpen(true)} disabled={waiting}>{cap === undefined ? t.unitBudgetEditor.setBudget : t.unitBudgetEditor.editBudget}</button>
  </div>
  const remove = cap === undefined ? null : <RemoveBudget org={props.org} unit={props.unit} isWaiting={waiting} onComplete={completed} />
  return <>
    {children({ heading, remove })}
    {open ? <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}><BudgetSheet {...props} onClose={() => setOpen(false)} onComplete={completed} /></Suspense> : null}
  </>
}

export const heldBudgets = (me: Me | undefined, org: string, unit: string) =>
  me?.rootChanges?.filter(one => one.org === org && one.unit === unit && (one.kind === 'setUnitBudget' || one.kind === 'clearUnitBudget'))
