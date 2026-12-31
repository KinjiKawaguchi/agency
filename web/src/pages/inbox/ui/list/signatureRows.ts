import '@/i18n/areas/rootChanges'
import type { Messages } from '@/i18n/en'
import { describeChange, titleOfChange, type HeldNames } from '@/entities/root-change-wording'
import { matchesSign, type Conditions } from '../../model/conditions'
import type { SignEntry } from '../../model/entries'

/** Search both the short title on the row and the full terms in its detail. */
export function signatureRows(entries: readonly SignEntry[], t: Messages, names: HeldNames, conditions: Conditions) {
  return entries.flatMap((entry) => {
    const title = titleOfChange(entry.change, t.rootChanges, names)
    const detail = describeChange(entry.change, t.rootChanges, names)
    return matchesSign(entry, `${title}\n${detail}`, conditions) ? [{ ...entry, title }] : []
  })
}
