import type { ShownPlugin } from '@/api/pluginsAnswers'
import { useI18n } from '@/i18n'
import { Nothing, Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { Info } from '@/shared/ui/info'
import { PluginRow } from './PluginRow'
import '@/i18n/areas/pluginsPage'
import './plugins.css'

/** While the list is read: rows in the shape a plugin has, a mark and a bar for its name. */
const Waiting = ({ words }: { words: string }) => (
  <div role="status" aria-busy="true">
    <span className="sr-only">{words}</span>
    {[0, 1, 2, 3].map((row) => (
      <div key={row} className="plugin-head">
        <span className="plugin-face" />
        <Skeleton kind="short" />
      </div>
    ))}
  </div>
)

/**
 * The plugins this node can run, in the node's order: one list, in which a plugin keeps its place when it is turned on or off. Nothing is said to be in it until the node
 * has answered (`plugins` undefined). `listKey` is the list's key in the cache and `loading` the words for a reader of the screen while it waits, both given by the row.
 */
export function PluginsSection({ plugins, listKey, loading }: { plugins: readonly ShownPlugin[] | undefined; listKey: readonly string[]; loading: string }) {
  const text = useI18n().t.pluginsPage
  // A team's org is named only where the teams are in more than one org.
  const isManyOrgs = new Set(plugins?.flatMap((plugin) => plugin.attachedTo.map((unit) => unit.org))).size > 1
  return (
    <div className="org-parts">
      <Part title={text.title} icon="home" beside={<Info label={text.aboutOne(text.title)}>{text.about}</Info>}>
        {plugins === undefined ? (
          <Waiting words={loading} />
        ) : plugins.length === 0 ? (
          <Nothing icon="plug">{text.none}</Nothing>
        ) : (
          <ul className="plugins">
            {plugins.map((plugin) => (
              <PluginRow key={plugin.id} plugin={plugin} isManyOrgs={isManyOrgs} listKey={listKey} />
            ))}
          </ul>
        )}
      </Part>
    </div>
  )
}
