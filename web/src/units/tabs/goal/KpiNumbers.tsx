import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { ApiError } from '../../../api/client'
import { useApi } from '../../../api/context'
import { failureText } from '../../../api/failure'
import { writeFailureTail } from '../../../api/writeFailure'
import type { KpiInfo } from '../../../api/outcomesApi'
import { numberHistoryQuery } from '../../../api/lazyQueries/outcomes'
import { useI18n } from '../../../i18n'
import { IconButton } from '../../../icons/IconButton'
import { errorOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { formatKpiValue } from '../results/format'
import { checkNumber, replacedIn, type Problem } from '../../../outcomes/numberInput'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { useToast } from '../../../shared/Toasts'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/durationUnits'
import '../../../i18n/areas/unitTargetEditor'
import { outcomesCalls } from '../../../api/calls/outcomes'

/**
 * The line where the owner enters a number of a KPI for a day: the number, the day (the node's today unless changed), close, and save. The write is the owner's
 * session write of `POST …/outcomes/observations`, not a decision a device signs, so save is an icon. The node decides; the check here only says a mistake before it is sent.
 */
export function EnterLine({ org, kpi, today, onClose }: { org: string; kpi: KpiInfo; today: string; onClose: () => void }) {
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
      toast(text.saved(formatKpiValue(entry.value, kpi, locale, t.durationUnits), entry.date))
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
      <div className="unit-goal-enter-line">
        <input type="text" inputMode={isDuration ? 'text' : 'decimal'} placeholder={isDuration ? t.unitTargetEditor.durationHint : undefined} aria-label={text.value} value={form.value} onChange={(event) => setForm({ ...form, value: event.target.value })} aria-invalid={problem === 'value'} />
        <input type="date" aria-label={text.day} value={form.date} onChange={(event) => setForm({ ...form, date: event.target.value })} aria-invalid={problem === 'date'} />
        <IconButton icon="close" label={text.close} onClick={onClose} />
        <IconButton icon="check" type="submit" label={save.isPending ? text.saving : text.save} disabled={save.isPending} />
      </div>
      {problemText === undefined ? null : <p role="alert" className="unit-goal-problem">{problemText}</p>}
      {failure === undefined ? null : <p role="alert" className="unit-goal-problem">{failure}</p>}
    </form>
  )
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
    <ol className="unit-goal-history" aria-label={`${text.title}: ${kpi.label}`}>
      {entries.map((entry, index) => (
        <li key={`${entry.enteredAt}/${entry.date}/${index}`} className={replaced[index] === true ? 'is-replaced' : undefined}>
          <span className="muted">{fmt.shortDate(entry.date)}</span> {formatKpiValue(entry.value, kpi, locale, t.durationUnits)}
          {replaced[index] === true ? <i className="muted"> {text.replaced}</i> : null}
        </li>
      ))}
    </ol>
  )
}
