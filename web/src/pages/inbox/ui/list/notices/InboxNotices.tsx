import { useEffect } from 'react'
import { useI18n } from '@/i18n'
import { onDemand, useOnDemand, whenIdle } from '@/shared/lib/loading'
import { FramedNoticeContent } from '@/shared/ui/framed-notice-content'
import { PlainButton } from '@/shared/ui/plain-button'
import { useTeamsUnread, type TroubledTeam } from '@/shared/useTeamsUnread'
import type { Unsent } from './NoticesFrame'
import '@/i18n/areas/unreadTeams'

const frame = onDemand(async () => (await import('./NoticesFrame')).NoticesFrame)

interface Props {
  teams: readonly TroubledTeam[]
  unsent: Unsent
  onShowUnsent: (kind: keyof Unsent) => void
  isShort: boolean
  /** The viewer may be told of the nodes of their orgs: the frame reads that by itself, so it is needed before anything is known to be wrong. */
  hasNodes: boolean
  /** Whether the list is on the screen: one behind an open request says nothing for the page. */
  isSeen: boolean
}

/**
 * What went wrong, over the list. The frame is asked for when there is something to say, and otherwise once the list is drawn, for what it reads by itself. Until it is here, and for good when its file cannot be loaded, the teams are said in plain words
 * with their reasons and their button, and each reply that was not sent says it in its own row.
 */
export function InboxNotices({ teams, unsent, onShowUnsent, isShort, hasNodes, isSeen }: Props) {
  const { t } = useI18n()
  const said = useTeamsUnread(teams, 'requests', isSeen)
  const { part: Frame, ask } = useOnDemand(frame)
  const hasAny = said !== undefined || unsent.unsent + unsent.unknown > 0
  useEffect(() => {
    if (hasAny) return ask()
    return hasNodes ? whenIdle(ask) : undefined
  }, [hasAny, hasNodes, ask])
  if (Frame !== undefined) return <Frame unsent={unsent} onShowUnsent={onShowUnsent} teams={said} isShort={isShort} />
  if (said === undefined) return null
  return <FramedNoticeContent isFramed={false} title={said.title} reason={said.reasons} actions={<PlainButton look="outline" onClick={said.readAgain}>{t.unreadTeams.readAgain}</PlainButton>} />
}
