import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/device/missingOrgs'
import { useOrgLabel } from '@/device/orgLabel'
import { useHasAskedToBeAdded, type SigningState } from '@/device/useDecide'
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
  const words = t.talk.composer
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  if (signing === 'unsupported') return <DockNotice what={words.cannotLead.unsupported} why={words.cannotUnsupported} isTrouble className="talk-cannot" />
  if (signing === 'unknown') return <DockNotice what={words.cannotLead.unknown} why={words.cannotUnknown} isTrouble role="status" className="talk-cannot" />
  if (signing !== 'not-added') return null
  const toBrowsers = { to: '/settings', search: { item: 'browsers' }, hash: MISSING_ORGS_ID } as const
  return hasAsked ? (
    <DockNotice what={words.cannotLead.asked} why={words.cannotAsked(labelOf(org))} className="talk-cannot">
      <Link {...toBrowsers}>{words.cannotAskedHow}</Link>
    </DockNotice>
  ) : (
    <DockNotice what={words.cannotLead.notAdded} why={words.cannotAddIn(labelOf(org))} isTrouble className="talk-cannot">
      <Link {...toBrowsers}>{t.desk.paper.cannotSign.add}</Link>
    </DockNotice>
  )
}
