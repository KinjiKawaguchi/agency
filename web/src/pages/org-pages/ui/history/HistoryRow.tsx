import type { HistoryEntry, SignerKey } from '@/api/clientApi'
import { memberNamed, WhoCard, type Named } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { Face } from '@/people/Face'
import { Badge } from '@/shared/ui/badge'
import { Info } from '@/shared/ui/info'
import { Changes } from './Changes'
import { changesOf, fittingOf, isLooking, signerOf, type Gap, type Looked, type Signer } from './historyLines'
import { useOwnWords } from './kinds'
import '@/i18n/areas/history'

const ICONS = { agent: 'agent', unit: 'person', root: 'key', recovery: 'key' } as const satisfies Record<SignerKey, IconName>

/** One entry of the history as the node says it: who signed it, its number and time, what the signature showed where it is not valid, whether it follows the one before, and its changes. */
export function HistoryRow({ org, entry, looked }: { org: string; entry: HistoryEntry; looked: Looked }) {
  const { t, fmt } = useI18n()
  const text = t.history
  const own = useOwnWords()
  const signer = signerOf(entry)
  return (
    <li className="hs-entry">
      <SignerFace signer={signer} />
      <div className="hs-body">
        <p className="hs-head">
          {signer === undefined ? <span className="hs-unknown">{text.signerUnknown}</span> : <SignerName signer={signer} who={whoSigned(org, entry, signer)} />}
          <span className="hs-when">
            <span>{text.number(entry.version)}</span>
            {entry.at === undefined ? null : <time dateTime={entry.at}>{fmt.clock(entry.at)}</time>}
          </span>
        </p>
        <Troubles entry={entry} />
        {/* What was opened of an entry is folded again when something else is looked for. An entry whose changes have no fields is shown whole. */}
        <Changes key={`${looked.kind}:${looked.words}`} changes={changesOf(entry)} fitting={fittingOf(entry, looked, own)} isWhole={isLooking(looked) && entry.changeDetails === undefined} />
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

/** The one who signed, by name, with the node's line on the key behind the ⓘ. Where the node names no one, that line stands in the place of the name, or that it was the recovery key. */
function SignerName({ signer, who }: { signer: Signer; who: Named | undefined }) {
  const text = useI18n().t.history
  const isRecovery = signer.key === 'recovery'
  const isLineShown = signer.name === undefined && !isRecovery
  return (
    <span>
      <span className="hs-signer" data-signer={signer.key}>
        {isLineShown ? text.signedBy(signer.said) : null}
        {who === undefined ? (
          signer.name === undefined ? null : <b>{signer.name}</b>
        ) : (
          <WhoCard isPressed side="bottom" who={who}>
            <b>{who.name}</b>
          </WhoCard>
        )}
        {/* An agent has a name as a person does: that it was an agent is said in words too. */}
        {signer.key === 'agent' && signer.name !== undefined ? <Badge variant="outline">{text.subjects.agent}</Badge> : null}
        {isRecovery ? <Badge variant="outline">{text.usedRecovery}</Badge> : null}
      </span>{' '}
      <Info label={text.aboutSignature}>
        <span>{text.valid}</span>
        {isLineShown ? null : <span className="hs-key">{text.signedBy(signer.said)}</span>}
      </Info>
    </span>
  )
}

/** What the node found wrong, or could not check, each in one line with why behind the ⓘ. */
function Troubles({ entry }: { entry: HistoryEntry }) {
  const text = useI18n().t.history
  const said = [
    ...(entry.signature === 'invalid' ? [{ kind: 'wrong', ...text.invalid }] : []),
    ...(entry.signature === 'notChecked' ? [{ kind: 'unsure', ...text.notChecked }] : []),
    ...(entry.follows === false ? [{ kind: 'wrong', ...text.fork }] : []),
    ...(entry.comparedWith === undefined ? [] : [{ kind: 'note', what: text.countedFrom.what(entry.comparedWith), why: text.countedFrom.why }]),
  ]
  return (
    <>
      {said.map(({ kind, what, why }) => (
        <p key={what} className="hs-trouble" data-kind={kind}>
          {what} <Info label={text.more(what)}>{why}</Info>
        </p>
      ))}
    </>
  )
}

/** Changes the node does not keep, in their place, so that a gap is never silent. */
export function GapRow({ first, last }: Gap) {
  const text = useI18n().t.history
  const what = text.notKept.what(first, last)
  return (
    <li className="hs-gap">
      {what} <Info label={text.more(what)}>{text.notKept.why}</Info>
    </li>
  )
}
