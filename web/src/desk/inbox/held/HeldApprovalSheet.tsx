import { Fragment } from 'react'
import type { RootChangeRef } from '../../../api/clientApi'
import { useI18n } from '../../../i18n'
import '../../../i18n/areas/deviceCustody'
import '../../../i18n/areas/heldApproval'
import type { ShownField } from '../../../i18n/en/heldApproval'
import { pageWordsOf } from '../../../rootchange/describe'
import type { HeldTerms } from '../../../rootchange/approval/terms'
import { useHeldNames } from '../../../rootchange/useHeldNames'
import { printable } from '../../../shared/printable'
import { DecideSheet } from '../DecideSheet'

/** The fields the sheet lists, in this order: every field of the change the approval names by its digest, but its handle and org (the heading says the org). */
const SHOWN: readonly ShownField[] = ['kind', 'member', 'label', 'device', 'key', 'keyCustody', 'team', 'epic', 'kpi', 'replaces', 'unit', 'value', 'by', 'weeklyBudgetUsd', 'after', 'changes', 'custody']

interface HeldApprovalSheetProps {
  terms: HeldTerms
  orgLabel: string
  isSending: boolean
  onConfirm: () => void
  onCancel: () => void
}

/**
 * The change as the root's node holds it, drawn from the very object whose digest the approval names: every field, as it came (made printable), and above them the page's own
 * sentence for the kind when it has one. The node's English words are not shown here: they are not what is approved.
 */
export function HeldApprovalSheet({ terms, orgLabel, isSending, onConfirm, onCancel }: HeldApprovalSheetProps) {
  const { t } = useI18n()
  const text = t.heldApproval
  const names = useHeldNames([terms.change])
  const sentence = pageWordsOf(terms.change, t.desk.rootChanges, names)
  return (
    <DecideSheet title={text.sheetTitle} onClose={onCancel}>
      <p>{text.sheetLead}</p>
      <div className="inbox-summary-box">
        <strong>{printable(orgLabel)}</strong>
        {sentence === undefined ? null : <span>{sentence}</span>}
      </div>
      <dl className="held-approval-fields">
        {SHOWN.flatMap((field) => {
          const shown = shownValue(terms.change, field, t)
          return shown === undefined ? [] : [
            <Fragment key={field}>
              <dt>{text.fields[field]}</dt>
              <dd>{shown}</dd>
            </Fragment>,
          ]
        })}
      </dl>
      <p className="hint">{text.life}</p>
      <div className="inbox-actions">
        <button type="button" className="btn primary" data-autofocus onClick={onConfirm} disabled={isSending} aria-busy={isSending}>
          {isSending ? text.sending : text.confirm}
        </button>
        <button type="button" className="btn" onClick={onCancel} disabled={isSending}>
          {text.cancel}
        </button>
      </div>
    </DecideSheet>
  )
}

/** One field as the sheet says it: a kind and a custody in the page's words, lines one after the other, and every text made printable. */
function shownValue(change: RootChangeRef, field: ShownField, t: ReturnType<typeof useI18n>['t']): string | undefined {
  const where = t.deviceCustody.where
  switch (field) {
    case 'kind':
      return t.heldApproval.kinds[change.kind]
    case 'keyCustody':
      return change.keyCustody === undefined ? undefined : where[change.keyCustody]
    case 'custody':
      return change.custody?.map((one) => where[one]).join(', ')
    case 'changes':
      return change.changes?.map(printable).join('; ')
    default: {
      const value = change[field]
      return value === undefined ? undefined : printable(String(value))
    }
  }
}
