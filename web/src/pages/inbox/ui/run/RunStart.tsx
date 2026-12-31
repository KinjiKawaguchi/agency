import '@/i18n/areas/oneByOne'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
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
      <Icon name="one-by-one" />
      {t.oneByOne.title}
    </PlainButton>
  )
}
