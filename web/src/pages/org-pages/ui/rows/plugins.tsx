import { lazyPage } from '@/shared/lib/lazyPage'
import { useI18n } from '@/i18n'
import { PLUGINS_KEY, usePlugins } from '../plugins/usePlugins'
import { ReadFailed, useOwnerOffer, useReadAgain, type PageRow } from '@/widgets/page-rows'
import '@/i18n/areas/settingsScreen'

/** The list of plugins is fetched when the page is opened: the code of the org's pages is the part every page shares. */
const PluginsSection = lazyPage(() => import('../plugins/PluginsSection').then((section) => ({ default: section.PluginsSection })))

/** The plugins of the node, for its owner: a failed read says so, with a way to read again only what failed. */
function Detail() {
  const { t } = useI18n()
  const access = usePlugins()
  const readAgain = useReadAgain(['me', 'about', PLUGINS_KEY[0]])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <PluginsSection plugins={access.status === 'available' ? access.plugins : undefined} listKey={PLUGINS_KEY} loading={t.settingsScreen.loading} />
}

export const pluginsRow: PageRow = {
  id: 'plugins',
  icon: 'plug',
  title: (t) => t.settingsScreen.rows.plugins,
  about: (t) => t.settingsScreen.about.plugins,
  useOffer: (context) => useOwnerOffer(context, usePlugins()),
  Detail,
}
