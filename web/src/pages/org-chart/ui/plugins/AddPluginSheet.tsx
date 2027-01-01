import { useId, useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { unitPluginsCalls, type PluginSpec } from '@/api/calls/unitPlugins'
import { useApi } from '@/api/context'
import { unitPluginsKeyOf } from '@/api/lazyQueries/unitPlugins'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainDialog } from '@/shared/ui/plain-dialog'
import { PlainRadio } from '@/shared/ui/plain-radio'
import { attachableSpecs, isAttachedTo } from './attachable'
import '@/i18n/areas/unitPlugins'
import './pluginSheet.css'

interface Props {
  org: string
  unit: string
  unitLabel: string
  plugins: readonly PluginSpec[]
  initial?: string | undefined
  onClose: () => void
}

/** Selects a plugin to attach with its defaults. Already attached plugins stay visible and cannot be chosen. */
export function AddPluginSheet({ org, unit, unitLabel, plugins, onClose, initial }: Props) {
  const { t } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  const name = useId()
  const text = { ...t.unitPlugins.attach, ...t.unitPlugins.webAttach }
  const listed = attachableSpecs(plugins)
  const [chosen, setChosen] = useState(() => listed.find((plugin) => plugin.id === initial && !isAttachedTo(plugin, org, unit))?.id)
  const mutation = useMutation({
    mutationFn: (plugin: string) => api.calls(unitPluginsCalls).attachPlugin(org, unit, plugin, {}),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
      onClose()
    },
    retry: false,
  })
  return (
    <PlainDialog title={text.title} onLeave={onClose}>
      <form className="plugin-sheet" onSubmit={(event) => { event.preventDefault(); if (chosen !== undefined && !mutation.isPending) mutation.mutate(chosen) }}>
        <p className="muted">{text.scope(unitLabel)}</p>
        <fieldset className="plugin-sheet-list" aria-label={text.title}>
          {listed.map((plugin) => {
            const isTaken = isAttachedTo(plugin, org, unit)
            return (
              <label key={plugin.id} className={`plugin-sheet-choice${isTaken ? ' is-taken' : ''}`}>
                <PlainRadio name={name} value={plugin.id} disabled={isTaken || mutation.isPending} checked={chosen === plugin.id} onChange={() => setChosen(plugin.id)} />
                <span className="plugin-sheet-choice-text">
                  <strong>{isTaken ? text.taken(plugin.label) : plugin.label}</strong>{' '}
                  <span className="muted">{plugin.reads}</span>
                </span>
              </label>
            )
          })}
        </fieldset>
        <p className="muted">{text.notAvailable}</p>
        {mutation.error === null ? null : <p role="alert">{writeFailureText(t, text.failed, mutation.error)}</p>}
        <div className="plugin-sheet-buttons">
          <PlainButton look="primaryLarge" type="submit" disabled={chosen === undefined || mutation.isPending}>{text.submit}</PlainButton>
          <PlainButton look="outlineLarge" className="disabled:pointer-events-none disabled:opacity-50" onClick={onClose} disabled={mutation.isPending}>{text.cancel}</PlainButton>
        </div>
      </form>
    </PlainDialog>
  )
}
