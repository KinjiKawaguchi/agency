import { lazy, Suspense } from 'react'
import { useI18n } from '@/i18n'
import { askAgain } from '@/shared/lib/loading'
import '@/i18n/areas/settingsNotices'

/** The words that hold for any browser: they stand in the picture's place until it is here, and stay where it cannot be loaded. */
const InWords = () => <>{useI18n().t.settingsNotices.allow.other}</>

/** The picture is loaded where a browser refuses the notifications, and is no part of the settings' weight. */
const HowToAllow = lazy(() =>
  askAgain(() => import('./HowToAllow')).then(
    (one) => ({ default: one.HowToAllow }),
    () => ({ default: InWords }),
  ),
)

/** How to let this site send notifications again. */
export const LoadedHowToAllow = () => (
  <Suspense fallback={<InWords />}>
    <HowToAllow />
  </Suspense>
)
