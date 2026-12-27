import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/device/missingOrgs'
import { useOrgLabel } from '@/device/orgLabel'
import { useHasAskedToBeAdded, type SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import './conversation.css'
import '@/i18n/areas/talk'

interface Props {
  signing: SigningState
  org: string
}

/**
 * Why the box to write cannot send, and what to do, said above the field: this browser is not in the org (or was removed from it), it asked and waits to be approved, the
 * node's list of devices could not be read, or its key cannot be made. Nothing while the answer is still coming, and nothing when the browser can sign.
 */
export function CannotSignNote({ signing, org }: Props) {
  const { t } = useI18n()
  const words = t.talk.composer
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  if (signing === 'unsupported') return <p className="muted talk-cannot">{words.cannotUnsupported}</p>
  if (signing === 'unknown') return <p className="muted talk-cannot" role="status">{words.cannotUnknown}</p>
  if (signing !== 'not-added') return null
  const toBrowsers = { to: '/settings', search: { item: 'browsers' }, hash: MISSING_ORGS_ID } as const
  return hasAsked ? (
    <p className="muted talk-cannot">
      {words.cannotAsked(labelOf(org))} <Link {...toBrowsers}>{words.cannotAskedHow}</Link>
    </p>
  ) : (
    <p className="muted talk-cannot">
      {words.cannotAddIn(labelOf(org))} <Link {...toBrowsers}>{t.desk.paper.cannotSign.add}</Link>
    </p>
  )
}
