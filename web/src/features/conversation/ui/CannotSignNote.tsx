import { useQueryClient } from '@tanstack/react-query'
import { useApi } from '@/api/context'
import { devicesQuery } from '@/api/queries'
import { plainLook, PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/chatState'
import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/shared/missingOrgs'
import { useOrgLabel } from '@/entities/viewer'
import { useHasAskedToBeAdded, type SigningState } from '@/device/signingState'
import { useI18n } from '@/i18n'
import { DockNotice } from './DockNotice'
import '@/i18n/areas/talk'

interface Props {
  signing: SigningState
  org: string
}

/**
 * Why the box to write cannot send, and what to do, said over the field: this browser is not in the org (or was removed from it), it asked and waits to be approved, the
 * node's list of devices could not be read, or its key cannot be made. Nothing while the answer is still coming, and nothing when the browser can sign. All but the wait
 * for an approval are red.
 */
export function CannotSignNote({ signing, org }: Props) {
  const { t } = useI18n()
  const queryClient = useQueryClient()
  const api = useApi()
  const words = t.talk.composer
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  if (signing === 'unsupported') return <DockNotice what={t.chatState.leads.unsupported} why={window.isSecureContext === false ? t.chatState.insecureWhy : t.chatState.unsupportedWhy} isTrouble className="talk-cannot" />
  if (signing === 'unknown') return (
    <DockNotice what={t.chatState.leads.unknown} isTrouble role="status" className="talk-cannot">
      <PlainButton look="outline" onClick={() => void queryClient.refetchQueries({ queryKey: devicesQuery(api).queryKey })}>{t.talk.readAgain}</PlainButton>
    </DockNotice>
  )
  if (signing !== 'not-added') return null
  const toBrowsers = { to: '/settings', search: { item: 'browsers' }, hash: MISSING_ORGS_ID } as const
  return hasAsked ? (
    <DockNotice what={t.chatState.leads.asked} why={words.cannotAsked(labelOf(org))} className="talk-cannot">
      <Link className={plainLook('outline')} {...toBrowsers}>{words.cannotAskedHow}</Link>
    </DockNotice>
  ) : (
    <DockNotice what={t.chatState.leads.notAdded} why={words.cannotAddIn(labelOf(org))} isTrouble className="talk-cannot">
      <Link className={plainLook('outline')} {...toBrowsers}>{t.chatState.register}</Link>
    </DockNotice>
  )
}
