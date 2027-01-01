import '@/i18n/areas/requestParts'
import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/shared/missingOrgs'
import { useOrgLabel } from '@/entities/viewer'
import { useHasAskedToBeAdded } from '@/entities/device-key'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { plainLook } from '@/shared/ui/plain-button'
import { useSaysHere } from '@/shared/saidByPage'

/** Said in place of what sends, on a device that cannot sign: why, and the way on. */
export function CannotSign({ signing, org, isInInfo = false }: { signing: 'not-added' | 'unsupported'; org: string; isInInfo?: boolean }) {
  const { t } = useI18n()
  const words = t.desk.paper.cannotSign
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  const titles = t.requestParts.signing
  const isWaiting = signing === 'not-added' && hasAsked
  useSaysHere('registration', signing === 'not-added' && !isWaiting && !isInInfo)
  const title = signing === 'unsupported' ? titles.unsupported : isWaiting ? titles.waiting : titles.notRegistered
  const sentence = signing === 'unsupported' ? words.unsupported : hasAsked ? words.asked(labelOf(org)) : words.promptIn(labelOf(org))
  const action = signing === 'not-added' ? (
    <Link className={plainLook('outline')} to="/settings" search={{ item: 'browsers' }} hash={MISSING_ORGS_ID}>
      {isWaiting ? words.askedHow : titles.register}
    </Link>
  ) : undefined
  return <FramedNotice className="doc-cannot-sign" title={title} reason={sentence} isWaiting={isWaiting} plainMark={<Icon name="info" />} isPolite actions={action} />
}
