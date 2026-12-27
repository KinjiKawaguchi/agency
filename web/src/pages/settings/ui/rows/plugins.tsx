import { lazyPage } from '@/shared/lib/lazyPage'
import { useI18n } from '@/i18n'
import { Skeleton } from '@/shared/Skeleton'
import { PLUGINS_KEY, usePlugins } from '../plugins/usePlugins'
import { ReadFailed } from '../ReadFailed'
import type { SettingsRow } from '../../model/row'
import { useOwnerOffer, useReadAgain } from './ownerOffer'
import '@/i18n/areas/settingsScreen'

/** The list of plugins is fetched when the row is opened: the code of the settings is the part every row shares. */
const PluginsSection = lazyPage(() => import('../plugins/PluginsSection').then((section) => ({ default: section.PluginsSection })))

/** How many plugins are on, as the node said it: a bar until it has, and never a number it has not given. */
function Value() {
  const { t } = useI18n()
  const access = usePlugins()
  if (access.status === 'unknown') return <>{t.settingsScreen.values.unreadable}</>
  if (access.status !== 'available' || access.plugins === undefined) return <Skeleton kind="short" />
  return <>{t.settingsScreen.values.pluginsOn(access.plugins.filter((plugin) => plugin.isOn).length)}</>
}

/** The plugins of the node, for its owner: a failed read says so, with a way to read again only what failed. */
function Detail() {
  const { t } = useI18n()
  const access = usePlugins()
  const readAgain = useReadAgain(['me', 'about', PLUGINS_KEY[0]])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <PluginsSection plugins={access.status === 'available' ? access.plugins : undefined} listKey={PLUGINS_KEY} loading={t.settingsScreen.loading} />
}

export const pluginsRow: SettingsRow = {
  id: 'plugins',
  icon: 'plug',
  group: 'org',
  title: (t) => t.settingsScreen.rows.plugins,
  about: (t) => t.settingsScreen.about.plugins,
  useOffer: (context) => useOwnerOffer(context, usePlugins()),
  Value,
  Detail,
}
