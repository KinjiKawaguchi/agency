import { Link } from '@tanstack/react-router'
import { useApi } from '@/api/context'
import { orgPluginsQuery } from '@/api/lazyQueries/unitPlugins'
import type { ShownPlugin } from '@/api/pluginsAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { useRead } from '@/reading/useRead'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Fold } from '@/shared/ui/fold'
import { Info } from '@/shared/ui/info'
import { PlainBadge } from '@/shared/ui/plain-badge'
import { UnitName } from './UnitName'
import '@/i18n/areas/pluginsPage'
import '@/i18n/areas/settingsPlugins'

type Team = ShownPlugin['attachedTo'][number]
type Key = NonNullable<ShownPlugin['keys']>[number]

/** Whether the node says that a rule of the plugin is not kept for the team. Before it has said so, and where it cannot be read, nothing is claimed; and a plugin that is off is not read. */
function useIsBroken(plugin: ShownPlugin, team: Team): boolean {
  const read = useRead({ ...orgPluginsQuery(useApi(), team.org), enabled: plugin.isOn })
  if (!plugin.isOn || read.status !== 'complete' || read.refreshFailed !== undefined) return false
  return read.value.attachments.some((one) => one.unit === team.unit && one.plugin === plugin.id && one.broken > 0)
}

/** A team that uses the plugin, which opens the team's page. */
function TeamRow({ plugin, team, isManyOrgs }: { plugin: ShownPlugin; team: Team; isManyOrgs: boolean }) {
  const { broken } = useI18n().t.pluginsPage
  const isBroken = useIsBroken(plugin, team)
  return (
    <li>
      <Link className="plugin-team" to="/org/{-$org}/{-$unit}" params={{ org: team.org, unit: team.unit }}>
        <Icon name="org-chart" />
        <span>
          <UnitName org={team.org} unit={team.unit} withOrg={isManyOrgs} />
        </span>
        {isBroken ? (
          <span className="plugin-broken" role="img" title={broken} aria-label={broken}>
            <AlertMark />
          </span>
        ) : null}
        <Icon name="back" />
      </Link>
    </li>
  )
}

/** A key the plugin needs, by its name alone, and whether it is set. */
function KeyRow({ of: key }: { of: Key }) {
  const text = useI18n().t.pluginsPage.key
  return (
    <li>
      <Icon name="key" />
      <span>{key.name}</span>
      {key.isSet ? (
        <PlainBadge variant="secondary">
          <Icon name="check" />
          {text.isSet}
        </PlainBadge>
      ) : (
        <>
          <PlainBadge variant="outline" className="to-do">
            {text.notSet}
          </PlainBadge>
          <Info label={text.howTo(key.name)}>{text.steps}</Info>
        </>
      )}
    </li>
  )
}

/** What hangs under a plugin: its keys, which matter only while it is on, and the teams that use it, which stay while it is off, since the node keeps them. */
export function PluginUses({ plugin, isManyOrgs }: { plugin: ShownPlugin; isManyOrgs: boolean }) {
  const { t } = useI18n()
  const isUnread = plugin.isOn && plugin.keys === undefined
  const keys = plugin.isOn && plugin.keys !== undefined ? plugin.keys : undefined
  return (
    <Fold isOpen={isUnread || (keys !== undefined && keys.length > 0) || plugin.attachedTo.length > 0}>
      <ul className="plugin-uses">
        {isUnread ? (
          <li className="muted">
            <Icon name="key" />
            <span>{t.settingsPlugins.keysUnreadable}</span>
          </li>
        ) : null}
        {keys?.map((key) => (
          <KeyRow key={key.name} of={key} />
        ))}
        {plugin.attachedTo.map((team) => (
          <TeamRow key={`${team.org}/${team.unit}`} plugin={plugin} team={team} isManyOrgs={isManyOrgs} />
        ))}
      </ul>
    </Fold>
  )
}
