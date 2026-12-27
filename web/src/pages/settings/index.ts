import { lazyPage } from '@/shared/lib/lazyPage'

/** The settings, loaded when they are opened. */
export const SettingsPage = lazyPage(() => import('./ui/SettingsPage').then((page) => ({ default: page.SettingsPage })))
