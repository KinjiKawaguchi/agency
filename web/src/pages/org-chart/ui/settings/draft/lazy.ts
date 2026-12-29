import { lazy } from 'react'
import { askAgain } from '@/shared/lib/loading'

/** Load when the settings page is opened. The chart has no entry until the approval sheet is available. */
export const TeamSettings = lazy(() => askAgain(() => import('./TeamSettings')))
export const AgentSettings = lazy(() => askAgain(() => import('./AgentSettings')))
