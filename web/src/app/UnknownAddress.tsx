import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import { NotThere } from '../shared/ui/not-there'
import './unknownAddress.css'
import '../i18n/areas/unknownAddress'

/** What stands where no page answers the address, with the way to the inbox. */
export function UnknownAddress() {
  const { t } = useI18n()
  return (
    <div className="unknown-address">
      <NotThere line={t.unknownAddress.notFound}>
        <Link to="/desk">{t.unknownAddress.toInbox}</Link>
      </NotThere>
    </div>
  )
}
