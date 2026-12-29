import type { HistoryEntry } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import { isFirstKept } from './historyLines'
import type { Signer } from './signer'
import '@/i18n/areas/history'

/**
 * What the node recorded of an entry, behind the ⓘ beside its number: the key that signed it, what its changes are counted from, and the node's own sentences. Those say more than the fields that the
 * page words do (what a budget became, who answers only). Nothing where the entry shows all of it by itself.
 */
export function EntryRecord({ entry, signer }: { entry: HistoryEntry; signer: Signer | undefined }) {
  const text = useI18n().t.history
  // Without the fields the sentences are the entry's lines, and without a name the line on the key stands in its place.
  const sentences = entry.changeDetails === undefined || isFirstKept(entry) ? [] : entry.changes
  const isKeyShown = signer !== undefined && signer.name === undefined && signer.key !== 'recovery'
  if (signer === undefined && entry.comparedWith === undefined && sentences.length === 0) return null
  return (
    <Info label={text.record}>
      <span className="hs-card">
        <b>{text.record}</b>
        {signer === undefined ? null : <span>{text.valid}</span>}
        {signer === undefined || isKeyShown ? null : <span>{text.signedBy(signer.said)}</span>}
        {entry.comparedWith === undefined ? null : (
          <>
            <span>{text.countedFrom.what(entry.comparedWith)}</span>
            <span>{text.countedFrom.why}</span>
          </>
        )}
        {sentences.map((said, at) => (
          <span key={`${at}:${said}`} lang="en">
            {said}
          </span>
        ))}
      </span>
    </Info>
  )
}
