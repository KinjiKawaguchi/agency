import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId } from 'react'
import { pluginsCalls } from '@/api/calls/plugins'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { unitPluginsKeyOf } from '@/api/lazyQueries/unitPlugins'
import type { ShownPlugin } from '@/api/pluginsAnswers'
import { SignInExpiredError } from '@/api/session'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Info } from '@/shared/ui/info'
import { PlainSwitch } from '@/shared/ui/plain-switch'
import { PluginUses } from './PluginUses'
import '@/i18n/areas/pluginsPage'
import '@/i18n/areas/settingsPlugins'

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
    onSuccess: (switched) => {
      queryClient.setQueryData<readonly ShownPlugin[]>(listKey, (list) => list?.map((one) => (one.id === switched.id ? switched : one)))
      // What the node says of the teams of a plugin changes with its switch.
      for (const org of new Set(switched.attachedTo.map((team) => team.org))) void queryClient.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
    },
    onError: (error) => {
      if (isGone(error)) void queryClient.invalidateQueries({ queryKey: listKey })
    },
  })
}

/** One plugin: its mark, its name, what it reads behind an ⓘ, its switch, and under it the keys it needs and the teams that use it. */
export function PluginRow({ plugin, isManyOrgs, listKey }: { plugin: ShownPlugin; isManyOrgs: boolean; listKey: readonly string[] }) {
  const { t } = useI18n()
  const text = t.settingsPlugins
  const name = useId()
  const change = useSwitch(plugin, listKey)
  const failure = change.error === null || isGone(change.error) ? undefined : text.switchFailed[kindOf(change.error)]
  return (
    <li className="plugin" data-off={plugin.isOn ? undefined : ''}>
      <div className="plugin-head">
        <span className="plugin-face">
          <Icon name="plug" />
        </span>
        <b id={name}>{plugin.label}</b>
        <Info label={t.pluginsPage.aboutOne(plugin.label)}>{plugin.reads}</Info>
        {/* It stands as the node last said, and takes no other press until the node has answered this one. */}
        <PlainSwitch aria-labelledby={name} isOn={plugin.isOn} isBusy={change.isPending} onPress={() => change.mutate()} />
        <span className="sr-only" role="status">
          {change.isPending ? (plugin.isOn ? text.turningOff : text.turningOn) : null}
        </span>
      </div>
      {failure === undefined ? null : (
        <p className="plugin-failed" role="alert">
          {failure}
        </p>
      )}
      <PluginUses plugin={plugin} isManyOrgs={isManyOrgs} />
    </li>
  )
}
