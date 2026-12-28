import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/shared/ui/theme.css'
import '@/i18n/areas/orgUnits'

/** The files of a part of the chart page did not come. After a second time a newer version may be installed, as for a page (`shared/lib/lazyPage.tsx`), and the page is to be loaded again. */
export function PartNotLoaded({ failures, onTryAgain }: { failures: number; onTryAgain: () => void }) {
  const { t } = useI18n()
  const mayBeNewVersion = failures >= 2
  return (
    <div className="unit-not-loaded" role="alert">
      <span>{t.orgUnits.notLoaded}</span>
      <PlainButton look="outline" onClick={mayBeNewVersion ? () => window.location.reload() : onTryAgain}>
        {mayBeNewVersion ? t.app.pageLoad.reload : t.app.pageLoad.again}
      </PlainButton>
    </div>
  )
}
