import '@/i18n/areas/chatState'
import { useI18n } from '@/i18n'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { DockNotice } from './DockNotice'
import { LaterState } from './states/LaterState'
import './dock.css'
import '@/i18n/areas/talk'

// Start loading the microphone and writing controls with the conversation, independently of its read states.
const writing = onDemand(() => import('./Composer').then((module) => module.Composer))
void writing.load().catch(() => undefined)

interface Props {
  org: string
  team: string
  talkWith: string
  label: string
  isAway: boolean
  /** Given once a later read has failed: asks again. */
  onStale: (() => void) | undefined
  /** The way to the newest entry, offered while the owner reads above it. */
  toNewest: { isOffered: boolean; hasNew: boolean; go: () => void }
}

/** The foot of a chat: what there is to know before writing, a line each, and the box to write. */
export function Dock({ org, team, talkWith, label, isAway, onStale, toNewest }: Props) {
  const { t } = useI18n()
  return (
    <div className="talk-dock">
      {toNewest.isOffered ? <LaterState>{({ ToNewest }) => <ToNewest hasNew={toNewest.hasNew} onPress={toNewest.go} />}</LaterState> : null}
      {onStale === undefined ? null : <LaterState>{({ StaleLine }) => <StaleLine onAgain={onStale} />}</LaterState>}
      {isAway ? <DockNotice what={t.chatState.awayTitle(label)} why={t.chatState.away} className="talk-away" /> : null}
      <OnDemandPart source={writing} shape={null}>{(Composer) => <Composer org={org} team={team} talkWith={talkWith} label={label} />}</OnDemandPart>
    </div>
  )
}
