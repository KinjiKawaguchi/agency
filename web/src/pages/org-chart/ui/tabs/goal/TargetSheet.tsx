import { useEffect, useId, useRef, useState } from 'react'
import { useMutation } from '@tanstack/react-query'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { Input } from '@/shared/ui/input'
import { NativeSelect, NativeSelectOption } from '@/shared/ui/native-select'
import { durationSeconds } from '@/trends/durationText'
import { formatKpiValue } from './format'
import { isCalendarDay, valueProblem, valueUnit } from './targetForm'
import { targetChangeCalls, type TargetChangeAnswer, type TargetRequest } from './targetChanges'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitTargetEditor'
import './targetSheet.css'

/** What the sheet is for: a target for a KPI the unit has none for (a choice among `choices`), or the unit's own target for one KPI, to change or to remove. */
export type SheetMode = { choices: readonly Kpi[] } | { kpi: Kpi; own: Target }

interface Props {
  org: string
  unit: string
  unitLabel: string
  mode: SheetMode
  onClose: () => void
  onComplete: (answer: TargetChangeAnswer, request: TargetRequest) => void
}

export default function TargetSheet(props: Props) {
  const { t } = useI18n()
  const dialog = useRef<HTMLDialogElement>(null)
  // Stryker disable OptionalChaining,ConditionalExpression,ArrayDeclaration: the ref is set when the effect runs; any element that holds the focus is an HTMLElement (the check is for the type); the list of dependencies is empty on purpose
  useEffect(() => {
    const element = dialog.current
    const opener = document.activeElement
    element?.showModal()
    return () => { element?.close(); if (opener instanceof HTMLElement) opener.focus() }
  }, [])
  // Stryker restore OptionalChaining,ConditionalExpression,ArrayDeclaration
  return (
    <dialog ref={dialog} className="target-sheet" aria-label={t.unitTargetEditor.sheetTitle(props.unitLabel)} onCancel={props.onClose}>
      <h2>{t.unitTargetEditor.sheetTitle(props.unitLabel)}</h2>
      <TargetForm {...props} />
    </dialog>
  )
}

function TargetForm({ org, unit, mode, onClose, onComplete }: Props) {
  const { t, locale } = useI18n()
  const api = useApi()
  const ids = { kpi: useId(), value: useId(), day: useId(), unit: useId(), hint: useId() }
  const own = 'own' in mode ? mode.own : undefined
  // The field opens with the target as the card writes it: a duration for a KPI in seconds, else the definition's own text.
  const ownText = 'own' in mode ? (mode.kpi.unit === 'seconds' ? formatKpiValue(Number(mode.own.value), mode.kpi, locale, t.durationUnits) : mode.own.value) : ''
  const [kpiId, setKpiId] = useState(() => ('kpi' in mode ? mode.kpi.id : mode.choices[0]?.id))
  const [value, setValue] = useState(ownText)
  // Stryker disable next-line StringLiteral: a date field takes no text that is not a day, so any other start is shown empty
  const [day, setDay] = useState(own?.by ?? '') // stand-in-ok(device): the draft of a form the viewer fills in; an empty field is not a value of the node
  const [isDayTouched, setIsDayTouched] = useState(false)
  const kpi = 'kpi' in mode ? mode.kpi : mode.choices.find((one) => one.id === kpiId)
  const unitText = kpi === undefined ? undefined : valueUnit(kpi, t.unitTargetEditor.durationHint)
  const mutation = useMutation({
    mutationFn: (request: TargetRequest) => (request.kind === 'clear' ? api.calls(targetChangeCalls).clear(org, unit, request.input) : api.calls(targetChangeCalls).set(org, unit, request.input)),
    onSuccess: (answer, request) => onComplete(answer, request),
    retry: false,
  })
  const isDuration = kpi?.unit === 'seconds'
  // What the definition holds: for a duration, its seconds (the target as it stands when the text was not touched, since the card rounds what it writes).
  const sent = isDuration ? (own !== undefined && value === ownText ? own.value : durationSeconds(value, t.durationUnits)) : value
  const problem = value === '' ? undefined : isDuration ? (sent === undefined ? 'duration' : undefined) : valueProblem(value)
  const draft = kpi !== undefined && sent !== undefined && value !== '' && problem === undefined && isCalendarDay(day) ? { kpi: kpi.id, value: sent, by: day } : undefined
  const isChanged = own === undefined || value !== ownText || day !== own.by
  const isRefused = mutation.error instanceof ApiError && (mutation.error.status === 403 || mutation.error.status === 404)
  const isLocked = mutation.isPending || isRefused
  const send = (request: TargetRequest) => { if (!isLocked) mutation.mutate(request) }
  return (
    <form onSubmit={(event) => { event.preventDefault(); if (draft !== undefined && isChanged) send({ kind: 'set', input: draft }) }}>
      {'kpi' in mode ? <p className="target-sheet-kpi">{mode.kpi.label}</p> : (
        <>
          <label htmlFor={ids.kpi}>{t.unitTargetEditor.kpiInput}</label>
          <NativeSelect id={ids.kpi} value={kpiId} disabled={isLocked} onChange={(event) => setKpiId(event.target.value)}>
            {mode.choices.map((one) => <NativeSelectOption key={one.id} value={one.id}>{one.label}</NativeSelectOption>)}
          </NativeSelect>
        </>
      )}
      <label htmlFor={ids.value}>{t.unitTargetEditor.valueInput}</label>
      <div className="target-sheet-value">
        <Input id={ids.value} inputMode={isDuration ? 'text' : 'decimal'} autoComplete="off" value={value} disabled={isLocked} aria-invalid={problem !== undefined} aria-describedby={problem === undefined ? undefined : ids.hint}
          onChange={(event) => setValue(event.target.value)} />
        {unitText === undefined ? null : <span id={ids.unit} className="muted">{unitText}</span>}
      </div>
      {problem === undefined ? null : <p id={ids.hint} className="target-sheet-error">{problem === 'trailingZero' ? t.unitTargetEditor.valueTrailingZero : problem === 'duration' ? t.unitTargetEditor.valueDuration : t.unitTargetEditor.valueForm}</p>}
      <label htmlFor={ids.day}>{t.unitTargetEditor.dayInput}</label>
      <Input id={ids.day} type="date" value={day} disabled={isLocked} aria-invalid={isDayTouched && !isCalendarDay(day)} onChange={(event) => { setDay(event.target.value); setIsDayTouched(true) }} />
      {isDayTouched && !isCalendarDay(day) ? <p className="target-sheet-error">{t.unitTargetEditor.dayInvalid}</p> : null}
      <Failure error={mutation.error} />
      <div className="target-sheet-buttons">
        <Button type="submit" size="lg" disabled={isLocked || draft === undefined || !isChanged}>{t.unitTargetEditor.requestChange}</Button>
        <Button variant="outline" size="lg" onClick={onClose} disabled={mutation.isPending}>{t.unitTargetEditor.cancelChange}</Button>
        {'kpi' in mode ? <Button variant="ghost" size="lg" disabled={isLocked} onClick={() => send({ kind: 'clear', input: { kpi: mode.kpi.id } })}>{t.unitTargetEditor.removeTarget}</Button> : null}
      </div>
    </form>
  )
}

/** What happened to the request for the change, in our words by what the node answered: its own sentence only for a refusal that has no code for the reason. */
function Failure({ error }: { error: Error | null }) {
  const { t } = useI18n()
  if (error === null) return null
  return <p role="alert">{writeFailureText(t, t.unitTargetEditor.notChanged, error)}</p>
}
