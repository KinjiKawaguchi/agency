import { useMutation, useQueryClient } from '@tanstack/react-query'
import { unitPluginsCalls } from '../../api/calls/unitPlugins'
import { useApi } from '../../api/context'
import { unitPluginsKeyOf } from '../../api/lazyQueries/unitPlugins'
import { writeFailureText } from '../../api/writeFailure'
import { useI18n } from '../../i18n'
import '../../i18n/areas/unitPlugins'

interface Props {
  org: string
  unit: string
  plugin: string
}

/** 外す: detaches the plugin from the unit it is attached to. The node answers the same when it was not attached, so a second press does no harm. */
export function DetachButton({ org, unit, plugin }: Props) {
  const { t } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  const mutation = useMutation({
    mutationFn: () => api.calls(unitPluginsCalls).detachPlugin(org, unit, plugin),
    onSuccess: () => client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) }),
    retry: false,
  })
  return (
    <>
      <button type="button" className="btn quiet" disabled={mutation.isPending} onClick={() => mutation.mutate()}>{t.unitPlugins.attach.detach}</button>
      {mutation.error === null ? null : <p className="plugin-detach-failed" role="alert">{writeFailureText(t, t.unitPlugins.attach.detachFailed, mutation.error)}</p>}
    </>
  )
}
