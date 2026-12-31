export { dayMade } from './recoveryKeys'
export { RecoveryNotice } from './RecoveryNotice'
export { useRecoveryKeys, useStartedRecoveries } from './useRecoveryKeys'

/** The page of the keys, with its picture and its words, is fetched when it is opened: what imports this index does not carry it. */
export const loadRecoveryKeyPane = () => import('./RecoveryKeyPane').then((pane) => ({ default: pane.RecoveryKeyPane }))
