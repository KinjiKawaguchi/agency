import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { PlainDialog } from '@/shared/ui/plain-dialog'
import { valueUnit } from './targetForm'
import { TargetFailure, TargetFields } from './TargetFields'
import type { TargetChangeAnswer, TargetRequest } from './targetChanges'
import { useTargetDraft } from './useTargetDraft'
import { useTargetRequest } from './useTargetRequest'
import '@/i18n/areas/unitTargetEditor'
import './targetSheet.css'

/** The unit's own target for one KPI, to change or to remove. */
export interface SheetMode { kpi: Kpi; own: Target }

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
  return (
    <PlainDialog title={t.unitTargetEditor.sheetTitle(props.unitLabel)} onLeave={props.onClose}>
      <TargetForm {...props} />
    </PlainDialog>
  )
}

function TargetForm({ org, unit, mode, onClose, onComplete }: Props) {
  const { t } = useI18n()
  const { kpi, own } = mode
  const draft = useTargetDraft(kpi, own, own.by)
  const request = useTargetRequest(org, unit, onComplete)
  return (
    <form className="target-sheet" onSubmit={(event) => { event.preventDefault(); if (draft.input !== undefined && draft.isChanged) request.send({ kind: 'set', input: draft.input }) }}>
      <p className="target-sheet-kpi">{kpi.label}</p>
      <TargetFields draft={draft} valueLabel={t.unitTargetEditor.valueInput} after={valueUnit(kpi, t.unitTargetEditor.durationHint)} isLocked={request.isLocked} />
      <TargetFailure error={request.error} />
      <div className="target-sheet-buttons">
        <Button type="submit" size="lg" disabled={request.isLocked || draft.input === undefined || !draft.isChanged}>{t.unitTargetEditor.requestChange}</Button>
        <Button variant="outline" size="lg" onClick={onClose} disabled={request.isPending}>{t.unitTargetEditor.cancelChange}</Button>
        <Button variant="ghost" size="lg" disabled={request.isLocked} onClick={() => request.send({ kind: 'clear', input: { kpi: kpi.id } })}>{t.unitTargetEditor.removeTarget}</Button>
      </div>
    </form>
  )
}
