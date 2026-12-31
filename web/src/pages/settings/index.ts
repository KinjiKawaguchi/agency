import { lazy, type ComponentProps, type ComponentType } from 'react'
import { lazyPage } from '@/shared/lib/lazyPage'
import { askAgain } from '@/shared/lib/loading'
import type { SettingsMenu as Menu } from './ui/SettingsMenu'

/** The settings, loaded when they are opened. */
export const SettingsPage = lazyPage(() => import('./ui/SettingsPage').then((page) => ({ default: page.SettingsPage })))

/** The pages of the settings under their entry in the main menu, loaded with the settings. The menu works without them: when they cannot be fetched, the entry stands alone. */
export const SettingsMenu = lazy<ComponentType<ComponentProps<typeof Menu>>>(() => askAgain(() => import('./ui/SettingsPage')).then((page) => ({ default: page.SettingsMenu })).catch(() => ({ default: () => null })))
