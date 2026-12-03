import type { ShownPlugin } from '../../api/pluginsAnswers'
import { useI18n } from '../../i18n'
import { Skeleton } from '../../shared/Skeleton'
import { PluginLine } from './PluginLine'
import '../../i18n/areas/settingsPlugins'
import './plugins.css'

/** While the list is read: the first heading, which is always there, over bars for a name and what it reads. The second heading waits for a plugin that is off. */
function Waiting({ words }: { words: string }) {
  const { t } = useI18n()
  return (
    <div role="status" aria-busy="true" className="plugins">
      <span className="sr-only">{words}</span>
      <section className="plugins-group">
        <h2>{t.settingsPlugins.on}</h2>
        {[0, 1].map((line) => (
          <div key={line} className="plugin-line plugin-line-shape">
            <Skeleton kind="short" />
            <Skeleton kind="line" />
          </div>
        ))}
      </section>
    </div>
  )
}

/**
 * The plugins this node can run, in the node's order: the ones that are on, then the ones that can be turned on (shown only when there is one), and where a plugin is
 * attached to a unit, which is not here. Nothing is drawn until the node has answered (`plugins` undefined), so that "none" is said only of an answer. `listKey` is
 * the list's key in the cache and `loading` the settings' words for a reader of the screen while it waits, both given by the row so that this chunk loads nothing of
 * the settings' own.
 */
export function PluginsSection({ plugins, listKey, loading }: { plugins: readonly ShownPlugin[] | undefined; listKey: readonly string[]; loading: string }) {
  const { t } = useI18n()
  const text = t.settingsPlugins
  if (plugins === undefined) return <Waiting words={loading} />
  const on = plugins.filter((plugin) => plugin.isOn)
  const off = plugins.filter((plugin) => !plugin.isOn)
  // A unit's org is named only where the attachments are in more than one org.
  const isManyOrgs = new Set(plugins.flatMap((plugin) => plugin.attachedTo.map((unit) => unit.org))).size > 1
  return (
    <div className="plugins">
      <section className="plugins-group">
        <h2>{text.on}</h2>
        {on.length === 0 ? <p className="muted">{text.noneOn}</p> : on.map((plugin) => <PluginLine key={plugin.id} plugin={plugin} isManyOrgs={isManyOrgs} listKey={listKey} />)}
      </section>
      {off.length === 0 ? null : (
        <section className="plugins-group">
          <h2>{text.available}</h2>
          {off.map((plugin) => (
            <PluginLine key={plugin.id} plugin={plugin} isManyOrgs={isManyOrgs} listKey={listKey} />
          ))}
        </section>
      )}
      <p className="muted plugins-hint">{text.attachHint}</p>
    </div>
  )
}
