import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { OnDemandPart } from '@/shared/lib/loading'
import { runScreen } from './parts'
import type { RunScreenProps } from './RunScreen'
import './runPlace.css'

/** Over the page as the screen would be, with the way back. */
function RunMissing({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  const { t } = useI18n()
  return (
    <section className="run-missing" role="dialog" aria-modal="true" aria-label={t.desk.inbox.title}>
      <IconButton icon="close" label={t.desk.inbox.bar.close} onClick={onClose} />
      {children}
    </section>
  )
}

/** Where the screen stands, or, if its files did not come, the word that says so and the way back. */
export const RunPlace = (props: RunScreenProps) => (
  <OnDemandPart source={runScreen} shape={null} around={(standing) => (standing === null ? null : <RunMissing onClose={() => props.onClose([])}>{standing}</RunMissing>)}>
    {(RunScreen) => <RunScreen {...props} />}
  </OnDemandPart>
)
