import '../../../i18n/areas/unitBudgetEditor'
import { useEffect, useId, useRef, useState } from 'react'
import { useMutation } from '@tanstack/react-query'
import type { TabProps } from '..'
import type { UnitBudgets } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { ApiError } from '../../../api/errors'
import { MalformedAnswer } from '../../../api/malformedAnswer'
import { useI18n } from '../../../i18n'
import { budgetAmount, budgetChangeCalls, type BudgetChangeAnswer } from './budgetChanges'
import { parentBudget } from './budgetHint'
import './budgetSheet.css'

interface Props extends TabProps {
  budgets: UnitBudgets
  onClose: () => void
  onComplete: (answer: BudgetChangeAnswer, value: number | 'clear') => void
}

export default function BudgetSheet(props: Props) {
  const { t } = useI18n()
  const dialog = useRef<HTMLDialogElement>(null)
  const unit = props.chart.units.find(one => one.id === props.unit)
  useEffect(() => {
    const element = dialog.current
    const opener = document.activeElement
    element?.showModal()
    return () => { element?.close(); if (opener instanceof HTMLElement) opener.focus() }
  }, [])
  if (unit === undefined) throw new MalformedAnswer('missing budget unit')
  return <dialog ref={dialog} className="budget-sheet" aria-label={t.unitBudgetEditor.budgetSheetTitle(unit.label)} onCancel={props.onClose}>
    <h2>{t.unitBudgetEditor.budgetSheetTitle(unit.label)}</h2>
    <BudgetForm {...props} />
  </dialog>
}

function BudgetForm(props: Props) {
  const { org, unit, budgets, onClose, onComplete } = props
  const { t } = useI18n()
  const api = useApi()
  const inputId = useId()
  const cap = budgets.units.find(one => one.unit === unit)?.capUsd
  const [draft, setDraft] = useState(() => cap === undefined ? '' : String(cap))
  const [touched, setTouched] = useState(false)
  const amount = budgetAmount(draft)
  const mutation = useMutation({
    mutationFn: (value: number | 'clear') => value === 'clear' ? api.calls(budgetChangeCalls).clear(org, unit) : api.calls(budgetChangeCalls).set(org, unit, { weeklyBudgetUsd: value }),
    onSuccess: (answer, value) => onComplete(answer, value),
    retry: false,
  })
  const refused = mutation.error instanceof ApiError && (mutation.error.status === 403 || mutation.error.status === 404)
  const disabled = mutation.isPending || refused
  return <form onSubmit={event => { event.preventDefault(); if (!disabled && amount !== undefined && amount !== cap) mutation.mutate(amount) }}>
    <label htmlFor={inputId}>{t.unitBudgetEditor.budgetInput}</label>
    <input id={inputId} inputMode="numeric" min="0" step="1" autoFocus value={draft} disabled={disabled}
      aria-invalid={touched && amount === undefined} aria-describedby={`${inputId}-hint${touched && amount === undefined ? ` ${inputId}-error` : ''}`}
      onChange={event => { setDraft(event.target.value); setTouched(true) }} />
    {touched && amount === undefined ? <p id={`${inputId}-error`} className="budget-input-error">{t.unitBudgetEditor.budgetInvalid}</p> : null}
    <BudgetHint {...props} amount={amount} id={`${inputId}-hint`} />
    <BudgetFailure error={mutation.error} />
    <div className="budget-sheet-buttons">
      <button className="btn primary" disabled={disabled || amount === undefined || amount === cap}>{t.unitBudgetEditor.requestBudgetChange}</button>
      <button type="button" className="btn" onClick={onClose} disabled={mutation.isPending}>{t.unitBudgetEditor.cancelBudgetChange}</button>
      {cap === undefined ? null : <button type="button" className="btn quiet" disabled={disabled} onClick={() => mutation.mutate('clear')}>{t.unitBudgetEditor.removeBudget}</button>}
    </div>
  </form>
}

function BudgetFailure({ error }: { error: Error | null }) {
  const { t } = useI18n()
  if (error === null) return null
  if (error instanceof ApiError && error.status === 503) return <p role="status" className="muted">{t.unitBudgetEditor.budgetBusy}</p>
  const message = error instanceof ApiError && error.status >= 400 && error.status < 500
    ? t.unitBudgetEditor.budgetRefused(error.message) : error.message
  return <p role="alert">{message}</p>
}

function BudgetHint({ chart, budgets, unit, amount, id }: Props & { amount: number | undefined; id: string }) {
  const { t, fmt } = useI18n()
  const parent = parentBudget(chart, budgets, unit)
  const money = (value: number) => `$${fmt.integer(value)}`
  const over = parent?.cap !== undefined && amount !== undefined && parent.others + amount > parent.cap
  return <div id={id}>
    <p className="muted">{parent === undefined ? t.unitBudgetEditor.budgetRoot : parent.cap === undefined ? t.unitBudgetEditor.budgetParentUnset(parent.label)
      : t.unitBudgetEditor.budgetParent(parent.label, money(parent.cap), money(parent.others))}</p>
    {over && parent.cap !== undefined && amount !== undefined ? <p className="budget-notice">{t.unitBudgetEditor.budgetDraftOver(money(parent.others + amount), money(parent.cap))}</p> : null}
  </div>
}
