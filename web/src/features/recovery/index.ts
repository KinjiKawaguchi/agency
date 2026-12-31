export { dayMade } from './model/recoveryKeys'
export { RecoveryNotice } from './ui/RecoveryNotice'
export { useRecoveryKeys, useStartedRecoveries } from './model/useRecoveryKeys'

/** The page of the keys, with its picture and its words, is fetched when it is opened: what imports this index does not carry it. */
export const loadRecoveryKeyPane = () => import('./ui/RecoveryKeyPane').then((pane) => ({ default: pane.RecoveryKeyPane }))
