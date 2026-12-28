import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { LoadNotice } from '../shared/lib/loading'
import { PlainButton } from '../shared/ui/plain-button'

/**
 * What stands in a page's place when an error thrown while it is drawn reached the router: a part whose files did not come, or a fault of the page. The menu beside it
 * stays, so every other page can be opened, and an app on a home screen, which has no reload of its own, gets one here. The error itself is not said on the screen: the console has it.
 */
export function PageFailed() {
  const { t } = useI18n()
  const text = t.app.pageLoad
  return (
    <LoadNotice line={text.failed}>
      <PlainButton look="outline" onClick={() => window.location.reload()}>
        <Icon name="refresh" />
        {text.reload}
      </PlainButton>
    </LoadNotice>
  )
}
