import type { HistoryEntry, SignerKey } from '@/api/clientApi'
import { memberNamed, WhoCard, type Named } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { Face } from '@/entities/person'
import { Badge } from '@/shared/ui/badge'
import { Info } from '@/shared/ui/info'
import { Changes } from './Changes'
import { EntryRecord } from './EntryRecord'
import { changesOf, fittingOf, isFirstKept, isLooking, type Gap, type Looked, type OwnWords } from './historyLines'
import { signerOf, type Signer } from './signer'
import '@/i18n/areas/history'

const ICONS = { agent: 'agent', unit: 'person', root: 'key', recovery: 'key' } as const satisfies Record<SignerKey, IconName>

/** One entry of the history as the node says it: who signed it, its number and time, what is wrong with it, and its changes. */
export function HistoryRow({ org, entry, looked, own }: { org: string; entry: HistoryEntry; looked: Looked; own: OwnWords }) {
  const { t, fmt } = useI18n()
  const text = t.history
  const signer = signerOf(entry)
  return (
    <li className="hs-entry">
      <SignerFace signer={signer} />
      <div className="hs-body">
        <div className="hs-head">
          {signer?.key === 'agent' ? <span className="sr-only">{text.subjects.agent}</span> : null}
          {signer === undefined ? <b className="hs-unknown">{text.signerUnknown}</b> : <SignerName signer={signer} who={whoSigned(org, entry, signer)} />}
          {signer?.key !== 'agent' || entry.note === undefined ? null : (
            <Info label={text.asked}>
              <span className="hs-card">
                <b>{text.asked}</b>
                <span>{entry.note}</span>
                <span className="hs-whose">{text.askedBy}</span>
              </span>
            </Info>
          )}
          {signer?.key === 'recovery' ? <Badge variant="outline">{text.usedRecovery}</Badge> : null}
          <span className="hs-when">
            <EntryRecord entry={entry} signer={signer} />
            <span className="hs-number">{text.number(entry.version)}</span>
            {entry.at === undefined ? null : <time dateTime={entry.at}>{fmt.clock(entry.at)}</time>}
          </span>
        </div>
        <Troubles entry={entry} />
        {/* What was opened of an entry is folded again when something else is looked for. An entry whose changes have no fields is shown whole. */}
        {isFirstKept(entry) ? (
          <p className="hs-none">{text.nothingBefore}</p>
        ) : (
          <Changes key={`${looked.kind}:${looked.words}`} changes={changesOf(entry)} fitting={fittingOf(entry, looked, own)} isWhole={isLooking(looked) && entry.changeDetails === undefined} own={own} />
        )}
      </div>
    </li>
  )
}

/** The one who signed as the org knows them, by the id the node gives; none where it gives none. */
function whoSigned(org: string, { signer: said, agent }: HistoryEntry, { key, name }: Signer): Named | undefined {
  const id = key === 'agent' ? agent : said?.member
  return id === undefined || name === undefined ? undefined : memberNamed(org, { id, label: name, kind: key === 'agent' ? 'agent' : 'person' })
}

function SignerFace({ signer }: { signer: Signer | undefined }) {
  if (signer?.name !== undefined) return <Face label={signer.name} kind={signer.key === 'agent' ? 'agent' : 'human'} size="sm" />
  return (
    <span className="hs-face" data-known={signer !== undefined || undefined} aria-hidden="true">
      {signer === undefined ? '?' : <Icon name={ICONS[signer.key]} />}
    </span>
  )
}

/** The one who signed, by name. Where the node names no one, its line on the key stands in the place of the name; of a recovery key the badge beside it says enough. */
function SignerName({ signer, who }: { signer: Signer; who: Named | undefined }) {
  const text = useI18n().t.history
  if (signer.name === undefined && signer.key === 'recovery') return null
  return (
    <span className="hs-signer" data-signer={signer.key}>
      {signer.name === undefined ? (
        text.signedBy(signer.said)
      ) : who === undefined ? (
        <b>{signer.name}</b>
      ) : (
        <WhoCard isPressed side="bottom" who={who}>
          <b>{who.name}</b>
        </WhoCard>
      )}
    </span>
  )
}

/** What the node found wrong, or could not check: a line for each, which says why when it is pressed. */
function Troubles({ entry }: { entry: HistoryEntry }) {
  const text = useI18n().t.history
  const said = [
    ...(entry.signature === 'invalid' ? [{ isWrong: true, ...text.invalid }] : []),
    ...(entry.signature === 'notChecked' ? [{ isWrong: false, ...text.notChecked }] : []),
    ...(entry.follows === false ? [{ isWrong: true, ...text.fork }] : []),
  ]
  return (
    <>
      {said.map(({ isWrong, what, why }) => (
        <div key={what} className="hs-trouble" data-kind={isWrong ? 'wrong' : 'unsure'}>
          <Info label={text.more(what)} said={what} isTrouble={isWrong}>
            {why}
          </Info>
        </div>
      ))}
    </>
  )
}

/** Changes the node does not have, in their place, so that a gap is never silent. */
export function GapRow({ first, last, comparison }: Gap) {
  const text = useI18n().t.history
  const what = text.notKept.what(first, last)
  return (
    <li className="hs-gap">
      <Info label={text.more(what)} said={what}>
        <span>{text.notKept.why}</span> {comparison === undefined ? null : <span>{text.compared(comparison.priorVersion, comparison.version)}</span>}
      </Info>
    </li>
  )
}
