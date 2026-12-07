import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Fragment } from 'react'
import { useApi } from '../../api/context'
import { ApiError } from '../../api/errors'
import type { ShownPlugin } from '../../api/pluginsAnswers'
import { SignInExpiredError } from '../../api/session'
import { useI18n } from '../../i18n'
import { IconButton } from '../../icons/IconButton'
import { UnitName } from './UnitName'
import '../../i18n/areas/settingsPlugins'
import { pluginsCalls } from '../../api/calls/plugins'

type FailureKind = 'refused' | 'unreachable' | 'couldNotAnswer'

/** Which of the agreed sentences a failed switch says: never the node's own words. A sign-in that expired is a refusal (the banner above the page offers to renew it). */
const kindOf = (error: Error): FailureKind =>
  error instanceof SignInExpiredError ? 'refused' : !(error instanceof ApiError) ? 'unreachable' : error.status >= 400 && error.status < 500 ? 'refused' : 'couldNotAnswer'

const isGone = (error: unknown): boolean => error instanceof ApiError && error.status === 404

/** Turns the plugin on or off; the node's answer takes the place of its entry, and a plugin the node no longer has makes the list read again. */
function useSwitch(plugin: ShownPlugin, listKey: readonly string[]) {
  const api = useApi()
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => api.calls(pluginsCalls).switchPlugin(plugin.id, !plugin.isOn),
    onSuccess: (switched) => queryClient.setQueryData<readonly ShownPlugin[]>(listKey, (list) => list?.map((one) => (one.id === switched.id ? switched : one))),
    onError: (error) => {
      if (isGone(error)) void queryClient.invalidateQueries({ queryKey: listKey })
    },
  })
}

/** The keys a plugin uses, by name and whether each is set; nothing for one that uses none, and that they could not be read where the node could not tell. */
function Keys({ keys }: { keys: ShownPlugin['keys'] }) {
  const { t } = useI18n()
  const text = t.settingsPlugins
  if (keys === undefined) return <p className="plugin-quiet">{text.keysUnreadable}</p>
  if (keys.length === 0) return null
  return (
    <p className="plugin-quiet">
      {text.keys}
      {keys.map((key) => text.key(key.name, key.isSet)).join(text.separator)}
    </p>
  )
}

/** One plugin: its name, what it reads, the units it is attached to while it is on, its keys, and the switch at the end of the line. */
export function PluginLine({ plugin, isManyOrgs, listKey }: { plugin: ShownPlugin; isManyOrgs: boolean; listKey: readonly string[] }) {
  const { t } = useI18n()
  const text = t.settingsPlugins
  const change = useSwitch(plugin, listKey)
  const attached = plugin.isOn ? plugin.attachedTo : []
  const failure = change.error === null || isGone(change.error) ? undefined : text.switchFailed[kindOf(change.error)]
  return (
    <div className="plugin-line">
      <div className="plugin-text">
        <strong className="plugin-name">{plugin.label}</strong>
        <p className="plugin-quiet">
          {plugin.reads}
          {attached.length === 0 ? null : (
            <>
              {' · '}
              {text.attachedTo}
              {attached.map((unit, index) => (
                <Fragment key={`${unit.org}/${unit.unit}`}>
                  {index === 0 ? null : text.separator}
                  <UnitName org={unit.org} unit={unit.unit} withOrg={isManyOrgs} />
                </Fragment>
              ))}
            </>
          )}
        </p>
        <Keys keys={plugin.keys} />
        {failure === undefined ? null : (
          <p className="plugin-failed" role="alert">
            {failure}
          </p>
        )}
      </div>
      <IconButton
        icon={plugin.isOn ? 'remove' : 'add'}
        label={change.isPending ? (plugin.isOn ? text.turningOff : text.turningOn) : plugin.isOn ? text.turnOff(plugin.label) : text.turnOn(plugin.label)}
        disabled={change.isPending}
        onClick={() => change.mutate()}
      />
    </div>
  )
}
