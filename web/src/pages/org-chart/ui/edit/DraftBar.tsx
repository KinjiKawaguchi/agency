import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { PartAbout } from '@/shared/PartAbout'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/chartEdit'

interface Props {
  count: number
  check?: (() => void) | undefined
  discard?: (() => void) | undefined
  countControl?: (label: string) => ReactNode
}

export function DraftBar({ count, check, discard, countControl }: Props) {
  const { t: { chartEdit: words } } = useI18n()
  if (count === 0) return null
  const label = words.count(count)
  return <footer className="chart-draft">
    <div>
      {countControl ? countControl(label) : <span role="status">{label}</span>}
      {discard && <PartAbout title={words.discardTitle}>
        <p>{words.unsaved}</p>
        <PlainButton look="outline" onClick={discard}>{words.discard}</PlainButton>
      </PartAbout>}
      {check && <PlainButton look="primary" aria-haspopup="dialog" onClick={check}>{words.check}</PlainButton>}
    </div>
  </footer>
}
