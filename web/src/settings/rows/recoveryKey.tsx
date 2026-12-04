import { useI18n } from '../../i18n'
import { worstOf, type KeyState, type OrgKey } from '../../recovery/recoveryKeys'
import { useRecoveryKeys } from '../../recovery/useRecoveryKeys'
import { RecoveryKeyPane } from '../../recovery/RecoveryKeyPane'
import type { Reading } from '../../reading/reading'
import { Skeleton } from '../../shared/Skeleton'
import type { Offer, SettingsContext, SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

/**
 * What the node said, once it has said it. The row is drawn only for a viewer the node has answered about (as the owner of an org whose root key it holds), and an answer
 * already held stands when a later read of it fails: a read with nothing to show is no row at all, as for the other rows of the owner, so the settings do not hold a row
 * for a viewer they do not know.
 */
const keysOf = (reading: Reading<readonly OrgKey[]>): readonly OrgKey[] | undefined => (reading.status === 'complete' ? reading.value : reading.status === 'partial' ? reading.readSoFar : undefined)

/** The owner's row, there once the node has said whose root key it holds: a viewer the node holds no root key for has none, and neither has a member it hosts. */
function useOffer(context: SettingsContext): Offer {
  const keys = keysOf(useRecoveryKeys())
  if (!context.isMember) return 'no'
  if (keys === undefined) return 'loading'
  return keys.length === 0 ? 'no' : 'yes'
}

function Value() {
  const { t } = useI18n()
  const keys = keysOf(useRecoveryKeys())
  const state: KeyState | undefined = keys === undefined ? undefined : worstOf(keys)
  if (state === undefined) return <Skeleton kind="short" />
  const values = t.settingsScreen.values
  return <>{state === 'made' ? values.keyMade : state === 'notMade' ? values.keyNotMade : values.keyNotKnown}</>
}

function Detail() {
  const keys = keysOf(useRecoveryKeys())
  return keys === undefined ? <Skeleton kind="short" /> : <RecoveryKeyPane keys={keys} />
}

export const recoveryKeyRow: SettingsRow = {
  id: 'recoveryKey',
  group: 'security',
  title: (t) => t.settingsScreen.rows.recoveryKey,
  about: (t) => t.settingsScreen.about.recoveryKey,
  useOffer,
  Value,
  Detail,
}
