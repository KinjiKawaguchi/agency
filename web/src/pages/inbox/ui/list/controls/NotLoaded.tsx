import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'

/** Files of a part of the inbox did not come. After a second time a newer version may be installed, as for a page (`shared/lib/lazyPage.tsx`), and the page is to be loaded again. */
export function NotLoaded({ failures, onTryAgain }: { failures: number; onTryAgain: () => void }) {
  const { t } = useI18n()
  const text = t.app.pageLoad
  const mayBeNewVersion = failures >= 2
  return (
    <div className="inbox-not-loaded" role="alert">
      <span>{t.inboxPage.filters.notLoaded}</span>
      <PlainButton look="outline" onClick={mayBeNewVersion ? () => window.location.reload() : onTryAgain}>
        {mayBeNewVersion ? text.reload : text.again}
      </PlainButton>
    </div>
  )
}
