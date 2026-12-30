import { useI18n } from '@/i18n'
import { PartAbout } from '@/shared/PartAbout'
import { PlainButton } from '@/shared/ui/plain-button'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartEdit'

export function DraftBar({ check, discard }: { check: () => void; discard?: (() => void) | undefined }) {
  const { rows } = useDraft()
  const { t: { chartEdit: words } } = useI18n()
  if (rows.length === 0) return null
  return <footer className="chart-draft">
    <div>
      <span role="status">{words.count(rows.length)}</span>
      {discard && <PartAbout title={words.discardTitle}>
        <p>{words.unsaved}</p>
        <PlainButton look="outline" onClick={discard}>{words.discard}</PlainButton>
      </PartAbout>}
      <PlainButton look="primary" aria-haspopup="dialog" onClick={check}>{words.check}</PlainButton>
    </div>
  </footer>
}
