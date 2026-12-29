import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/device/missingOrgs'
import { useOrgLabel } from '@/device/orgLabel'
import { useHasAskedToBeAdded } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { plainLook } from '@/shared/ui/plain-button'

/** Said in place of what sends, on a device that cannot sign: why, and the way on. */
export function CannotSign({ signing, org }: { signing: 'not-added' | 'unsupported'; org: string }) {
  const { t } = useI18n()
  const words = t.desk.paper.cannotSign
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  const sentence = signing === 'unsupported' ? words.unsupported : hasAsked ? words.asked(labelOf(org)) : words.promptIn(labelOf(org))
  return (
    <div className="doc-cannot-sign" role="status">
      <p>{sentence}</p>
      {signing === 'not-added' ? (
        <Link className={plainLook('primary')} to="/settings" search={{ item: 'browsers' }} hash={MISSING_ORGS_ID}>
          {hasAsked ? words.askedHow : words.add}
        </Link>
      ) : null}
    </div>
  )
}
