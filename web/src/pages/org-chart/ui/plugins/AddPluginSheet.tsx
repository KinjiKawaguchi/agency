import { useId, useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { unitPluginsCalls, type PluginSpec } from '@/api/calls/unitPlugins'
import { useApi } from '@/api/context'
import { unitPluginsKeyOf } from '@/api/lazyQueries/unitPlugins'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group'
import { attachableSpecs, isAttachedTo } from './attachable'
import { PluginSheet } from './PluginSheet'
import '@/i18n/areas/unitPlugins'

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
  const choose = (value: unknown): void => setChosen(listed.find((plugin) => plugin.id === value)?.id)
  const mutation = useMutation({
    mutationFn: (plugin: string) => api.calls(unitPluginsCalls).attachPlugin(org, unit, plugin, {}),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
      onClose()
    },
    retry: false,
  })
  return (
    <PluginSheet title={text.title} onClose={onClose} onSubmit={(event) => { event.preventDefault(); if (chosen !== undefined && !mutation.isPending) mutation.mutate(chosen) }}>
      <p className="muted">{text.scope(unitLabel)}</p>
      <RadioGroup className="plugin-sheet-list" aria-label={text.title} value={chosen ?? null} onValueChange={choose} disabled={mutation.isPending}>
        {listed.map((plugin) => {
          const isTaken = isAttachedTo(plugin, org, unit)
          return (
            <label key={plugin.id} className={`plugin-sheet-choice${isTaken ? ' is-taken' : ''}`}>
              <RadioGroupItem value={plugin.id} disabled={isTaken} aria-labelledby={`${name}-${plugin.id}`} />
              <span className="plugin-sheet-choice-text" id={`${name}-${plugin.id}`}>
                <strong>{isTaken ? text.taken(plugin.label) : plugin.label}</strong>{' '}
                <span className="muted">{plugin.reads}</span>
              </span>
            </label>
          )
        })}
      </RadioGroup>
      <p className="muted">{text.notAvailable}</p>
      {mutation.error === null ? null : <p role="alert">{writeFailureText(t, text.failed, mutation.error)}</p>}
      <div className="plugin-sheet-buttons">
        <button className="btn primary" disabled={chosen === undefined || mutation.isPending}>{text.submit}</button>
        <button type="button" className="btn" onClick={onClose} disabled={mutation.isPending}>{text.cancel}</button>
      </div>
    </PluginSheet>
  )
}
