import { useId } from 'react'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { Input } from '@/shared/ui/input'
import type { TargetDraft } from './useTargetDraft'
import '@/i18n/areas/unitTargetEditor'
import './targetSheet.css'

interface Props {
  draft: TargetDraft
  /** The label of the value's field. */
  valueLabel: string
  /** What stands after the value: its unit, or which way is better. Nothing for a KPI that gives no unit. */
  after: string | undefined
  placeholder?: string | undefined
  isLocked: boolean
  /** A new target needs both fields, and they are marked so. */
  isRequired?: boolean
}

/** The mark of a field that has to be filled, drawn by the style so that the label's words stay as they are. The field itself says it to a screen reader. */
const Mark = () => <span className="target-required" aria-hidden="true" />

/** The value and the day of a target, each with what is wrong with it. */
export function TargetFields({ draft, valueLabel, after, placeholder, isLocked, isRequired }: Props) {
  const { t } = useI18n()
  const ids = { value: useId(), day: useId(), hint: useId() }
  const { problem } = draft
  return (
    <>
      <div className="target-field">
        <label htmlFor={ids.value}>{valueLabel}{isRequired ? <Mark /> : null}</label>
        <div className="target-sheet-value">
          <Input id={ids.value} inputMode={draft.isDuration ? 'text' : 'decimal'} autoComplete="off" placeholder={placeholder} value={draft.value} disabled={isLocked} aria-required={isRequired}
            aria-invalid={problem !== undefined} aria-describedby={problem === undefined ? undefined : ids.hint} onChange={(event) => draft.setValue(event.target.value)} />
          {after === undefined ? null : <span className="muted">{after}</span>}
        </div>
        {problem === undefined ? null : <p id={ids.hint} className="target-sheet-error">{problem === 'trailingZero' ? t.unitTargetEditor.valueTrailingZero : problem === 'duration' ? t.unitTargetEditor.valueDuration : t.unitTargetEditor.valueForm}</p>}
      </div>
      <div className="target-field">
        <label htmlFor={ids.day}>{t.unitTargetEditor.dayInput}{isRequired ? <Mark /> : null}</label>
        <Input id={ids.day} type="date" value={draft.day} disabled={isLocked} aria-invalid={draft.isDayInvalid} aria-required={isRequired} onChange={(event) => draft.setDay(event.target.value)} />
        {draft.isDayInvalid ? <p className="target-sheet-error">{t.unitTargetEditor.dayInvalid}</p> : null}
      </div>
    </>
  )
}

/** What happened to the request for the change, in our words by what the node answered: its own sentence only for a refusal that has no code for the reason. */
export function TargetFailure({ error }: { error: Error | null }) {
  const { t } = useI18n()
  if (error === null) return null
  return <p role="alert">{writeFailureText(t, t.unitTargetEditor.notChanged, error)}</p>
}
