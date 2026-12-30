import '@/i18n/areas/oneByOne'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import { RunPlace } from './RunPlace'
import { runScreen } from './parts'
import './runStart.css'

/** A load that fails ahead of time is not told: the screen's own place asks again, and says it. */
const warm = (): void => void runScreen.load().catch(() => undefined)

export type StartRun = (place: typeof RunPlace) => void

/** Starts going through the requests one after another. */
export function RunStart({ onStart }: { onStart: StartRun }) {
  const { t } = useI18n()
  return (
    <PlainButton look="primary" className="run-start" onPointerEnter={warm} onFocus={warm} onClick={() => onStart(RunPlace)}>
      <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
        <rect x="4" y="9.5" width="16" height="10" rx="2.5" fill="currentColor" fillOpacity="0.13" />
        <path d="M6.5 6.5h11M9 3.8h6" />
      </svg>
      {t.oneByOne.title}
    </PlainButton>
  )
}
