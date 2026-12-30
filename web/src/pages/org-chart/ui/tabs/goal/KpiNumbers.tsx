import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { ApiError } from '@/api/client'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { writeFailureTail } from '@/api/writeFailure'
import type { KpiInfo } from '@/api/outcomesApi'
import { numberHistoryQuery } from '@/api/lazyQueries/outcomes'
import { useI18n } from '@/i18n'
import { Input } from '@/shared/ui/input'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { IconButton } from '@/icons/IconButton'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { formatGoalValue } from './format'
import { checkNumber, replacedIn, type Problem } from '@/outcomes/numberInput'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useToast } from '@/shared/Toasts'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitTargetEditor'
import '@/i18n/areas/unitGoal'
import { outcomesCalls } from '@/api/calls/outcomes'

/**
 * The form where the owner enters a number of a KPI for a day, using the node's today unless changed. The node decides whether the owner's session write can be saved.
 */
export function EnterLine({ org, kpi, today, anchor, onClose }: { org: string; kpi: KpiInfo; today: string; anchor: HTMLButtonElement; onClose: () => void }) {
  const { t, locale } = useI18n()
  const text = t.outcomes.enter
  const api = useApi()
  const toast = useToast()
  const queryClient = useQueryClient()
  const [form, setForm] = useState({ date: today, value: '', note: '' })
  const [problem, setProblem] = useState<Problem | undefined>(undefined)
  const save = useMutation({
    mutationFn: (input: Parameters<ReturnType<typeof outcomesCalls>['enterNumber']>[1]) => api.calls(outcomesCalls).enterNumber(org, input),
    onSuccess: (entry) => {
      toast(text.saved(formatGoalValue(entry.value, kpi, locale, t.durationUnits), entry.date))
      setForm((now) => ({ ...now, value: '' }))
      void queryClient.invalidateQueries({ queryKey: ['outcomes', org] })
      void queryClient.invalidateQueries({ queryKey: ['readings', org] })
      void queryClient.invalidateQueries({ queryKey: ['number-history', org, kpi.id] })
    },
  })
  const failure = save.error === null ? undefined : failureOf(save.error, text, t)
  // A KPI in seconds is entered as a duration, as its card writes it, and the sentence for a value that is none says how.
  const isDuration = kpi.unit === 'seconds'
  const problemText = problem === undefined ? undefined : problem === 'value' && isDuration ? t.unitTargetEditor.valueDuration : text.problems[problem]
  return (
    <NumberPopover anchor={anchor} label={t.unitGoal.recordNumber(kpi.label)} onClose={onClose}>
      <form
        className="unit-goal-enter"
        aria-label={`${text.open}: ${kpi.label}`}
        onSubmit={(event) => {
          event.preventDefault()
          const checked = checkNumber(form, kpi.id, today, isDuration ? t.durationUnits : undefined)
          setProblem(checked.ok ? undefined : checked.problem)
          if (checked.ok) save.mutate(checked.input)
        }}
      >
        <label>{t.unitGoal.number}
          <Input type="text" inputMode={isDuration ? 'text' : 'decimal'} placeholder={isDuration ? t.unitTargetEditor.durationHint : undefined} value={form.value} onChange={(event) => setForm({ ...form, value: event.target.value })} aria-invalid={problem === 'value'} />
        </label>
        <label>{text.day}
          <Input type="date" value={form.date} onChange={(event) => setForm({ ...form, date: event.target.value })} aria-invalid={problem === 'date'} />
        </label>
        {problemText === undefined ? null : <p role="alert" className="unit-goal-problem">{problemText}</p>}
        {failure === undefined ? null : <p role="alert" className="unit-goal-problem">{failure}</p>}
        <PlainButton look="primary" type="submit" disabled={save.isPending}>{save.isPending ? text.saving : text.save}</PlainButton>
      </form>
    </NumberPopover>
  )
}

function NumberPopover({ anchor, label, onClose, children }: { anchor: HTMLButtonElement; label: string; onClose: () => void; children: ReactNode }) {
  const { t } = useI18n()
  const panel = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const box = panel.current
    if (box === null) return
    box.showPopover()
    const position = () => {
      const at = anchor.getBoundingClientRect()
      const { clientWidth, clientHeight } = document.documentElement
      const below = at.bottom + 8
      const top = below + box.offsetHeight <= clientHeight - 8 ? below : at.top - box.offsetHeight - 8
      box.style.left = `${Math.max(8, Math.min(at.right - box.offsetWidth, clientWidth - box.offsetWidth - 8))}px`
      box.style.top = `${Math.max(8, top)}px`
    }
    position()
    box.querySelector('input')?.focus({ preventScroll: true })
    window.addEventListener('resize', position)
    return () => window.removeEventListener('resize', position)
  }, [anchor])
  return <PlainPopover ref={panel} className="unit-goal-number-popover" aria-label={label}
    onToggle={(event) => { if (event.newState === 'closed') onClose() }}>
    <header><h5>{label}</h5><IconButton icon="close" label={t.outcomes.enter.close} onClick={() => { anchor.focus(); onClose() }} /></header>
    {children}
  </PlainPopover>
}

type EnterWords = ReturnType<typeof useI18n>['t']['outcomes']['enter']

/** A full measure and a non-owner say it in this form's own words; every other failure, with the node's reason only for a 400, in the catalog's. */
function failureOf(error: Error, text: EnterWords, t: ReturnType<typeof useI18n>['t']): string {
  if (error instanceof ApiError && error.status === 409) return text.full
  if (error instanceof ApiError && error.status === 403) return text.forbidden
  return writeFailureTail(t, error)
}

/** Every number entered for a KPI, newest first, each with its day; one that a later entry for its day replaced is marked, not hidden. Read once it is unfolded. */
export function History({ org, kpi }: { org: string; kpi: KpiInfo }) {
  const { t, fmt, locale } = useI18n()
  const text = t.outcomes.history
  const api = useApi()
  const history = useRead(numberHistoryQuery(api, org, kpi.id))
  if (history.status === 'unreadable') return <p className="muted" role="alert">{failureText(t, errorOf(history.failures))}</p>
  if (history.status !== 'complete') return <Loading quiet><Skeleton /></Loading>
  const entries = history.value
  if (entries.length === 0) return <p className="muted">{text.empty}</p>
  const replaced = replacedIn(entries)
  return (
    <table className="unit-goal-history" aria-label={`${text.title}: ${kpi.label}`}>
      <thead><tr><th scope="col">{t.outcomes.enter.day}</th><th scope="col">{t.unitGoal.number}</th></tr></thead>
      <tbody>
        {entries.map((entry, index) => (
          <tr key={`${entry.enteredAt}/${entry.date}/${index}`} className={replaced[index] === true ? 'is-replaced' : undefined}>
            <th scope="row"><time dateTime={entry.date}>{fmt.shortDate(entry.date)}</time></th>
            <td>{formatGoalValue(entry.value, kpi, locale, t.durationUnits)}
              {replaced[index] === true ? <i className="muted"> {text.replaced}</i> : null}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}
