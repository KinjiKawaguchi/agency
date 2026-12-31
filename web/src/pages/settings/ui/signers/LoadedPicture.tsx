import { lazy, Suspense, type ComponentType } from 'react'
import { askAgain } from '@/shared/lib/loading'
import type { Signer } from './ApprovingPicture'

interface Signers {
  asks: Signer
  agrees: Signer
}

/** The picture is loaded when a request is on the screen: it is no part of the settings' weight. The words beside it say the same, so one that cannot be loaded is left out. */
const ApprovingPicture = lazy<ComponentType<Signers>>(() =>
  askAgain(() => import('./ApprovingPicture')).then(
    (one) => ({ default: one.ApprovingPicture }),
    () => ({ default: () => null }),
  ),
)

/** How one is added, drawn. Its place is held while it loads, so that the code under it does not move. */
export const LoadedPicture = (props: Signers) => (
  <Suspense fallback={<span className="signers-picture" aria-hidden="true" />}>
    <ApprovingPicture {...props} />
  </Suspense>
)
