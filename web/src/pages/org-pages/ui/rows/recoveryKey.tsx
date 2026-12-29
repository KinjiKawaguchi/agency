import { useI18n } from '@/i18n'
import { useRecoveryKeys, useStartedRecoveries } from '@/recovery/useRecoveryKeys'
import type { Reading } from '@/reading/reading'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Skeleton } from '@/shared/Skeleton'
import type { Offer, PageRow, RowContext, RowMarkOf } from '@/widgets/page-rows'
import '@/i18n/areas/orgPages'
import '@/i18n/areas/settingsScreen'

/** The page itself, with its picture, is fetched when it is opened. */
const RecoveryKeyPane = lazyPage(() => import('@/recovery/RecoveryKeyPane').then((pane) => ({ default: pane.RecoveryKeyPane })))

/**
 * What the node said, once it has said it. The row is drawn only for a viewer the node has answered about (as the owner of an org whose root key it holds), and an answer
 * already held stands when a later read of it fails: a read with nothing to show is no row at all, as for the other rows of the owner, so the list does not hold a row
 * for a viewer it does not know.
 */
const heldOf = <One,>(reading: Reading<readonly One[]>): readonly One[] | undefined => (reading.status === 'complete' ? reading.value : reading.status === 'partial' ? reading.readSoFar : undefined)

/** The owner's row, there once the node has said whose root key it holds: a viewer the node holds no root key for has none, and neither has a member it hosts. */
function useOffer(context: RowContext): Offer {
  const keys = heldOf(useRecoveryKeys())
  if (!context.isMember) return 'no'
  if (keys === undefined) return 'loading'
  return keys.length === 0 ? 'no' : 'yes'
}

/**
 * What the row says of the keys. That a recovery was started comes first: it goes on by itself, and only this owner can cancel it. Then that the key of one org at least is missing, which is
 * the worst there is to say of several. A key the node did not speak of has no mark: it is not known to be missing, nor to be there.
 */
export function useKeyMark(): RowMarkOf | undefined {
  const { t } = useI18n()
  const isStarted = heldOf(useStartedRecoveries())?.some(() => true) === true
  const isMissing = heldOf(useRecoveryKeys())?.some((key) => key.state === 'notMade') === true
  if (isStarted) return { id: recoveryKeyRow.id, isWrong: true, label: t.orgPages.toCheck }
  return isMissing ? { id: recoveryKeyRow.id, label: t.settingsScreen.values.keyNotMade } : undefined
}

function Detail() {
  const keys = heldOf(useRecoveryKeys())
  const started = heldOf(useStartedRecoveries())
  return keys === undefined || started === undefined ? <Skeleton kind="short" /> : <RecoveryKeyPane keys={keys} started={started} />
}

export const recoveryKeyRow: PageRow = {
  id: 'recoveryKey',
  icon: 'key',
  title: (t) => t.settingsScreen.rows.recoveryKey,
  useOffer,
  Detail,
}
