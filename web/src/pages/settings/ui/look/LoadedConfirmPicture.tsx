import { lazy, Suspense } from 'react'
import { useI18n } from '@/i18n'
import { askAgain } from '@/shared/lib/loading'
import '@/i18n/areas/settingsLook'

/** What the picture shows, in words: they stand in its place until it is here, and stay where it cannot be loaded. */
const InWords = () => <>{useI18n().t.settingsLook.confirm.picture}</>

/** The picture is loaded beside the page and not with it: it is seen only once the ⓘ is pressed. */
const ConfirmPicture = lazy(() =>
  askAgain(() => import('./ConfirmPicture')).then(
    (one) => ({ default: one.ConfirmPicture }),
    () => ({ default: InWords }),
  ),
)

/** The same press with the setting on and off, drawn. */
export const LoadedConfirmPicture = () => (
  <Suspense fallback={<InWords />}>
    <ConfirmPicture />
  </Suspense>
)
