import { useId, useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { unitPluginsCalls, type Panel } from '../../api/calls/unitPlugins'
import { useApi } from '../../api/context'
import { unitPluginsKeyOf, unitPluginsQuery } from '../../api/lazyQueries/unitPlugins'
import { writeFailureText } from '../../api/writeFailure'
import { useI18n } from '../../i18n'
import { isAnswerLost } from '../../api/answerLost'
import { everyOf } from './panelRules'
import { PluginSheet } from './PluginSheet'
import { draftOf, intervalsOf, inputOf, isUnchanged, type SettingsDraft } from './settingsDraft'
import '../../i18n/areas/unitPlugins'

interface Props {
  org: string
  unit: string
  /** The panel the sheet was opened on: what a save is checked against. */
  opened: Panel
  draft: SettingsDraft
  onClose: () => void
}

/** A save that stopped before it was sent, or whose answer did not come: the sentence that says which. */
type Stop = 'changed' | 'notRead' | 'notKnown'

/**
 * The sheet of a plugin's settings on a unit: how often it is read, and whether a broken rule marks the unit in the tree. A save reads the unit's panels again first and sends nothing
 * when the attachment is no longer what the sheet was opened on (a write replaces the attachment, so it would drop what was changed elsewhere); a write whose answer did not come is
 * said to be not known, and the panels are read again.
 */
export function PluginSettingsSheet({ org, unit, opened, draft: initial, onClose }: Props) {
  const { t, locale } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  const every = useId()
  const [draft, setDraft] = useState(initial)
  const [stop, setStop] = useState<Stop>()
  const text = t.unitPlugins.settings
  const save = useMutation({
    mutationFn: async (): Promise<Stop | undefined> => {
      const fresh = await client.fetchQuery({ ...unitPluginsQuery(api, org, unit, locale), staleTime: 0 }).catch(() => undefined)
      if (fresh === undefined) return 'notRead'
      const own = fresh.panels.find((panel) => panel.plugin === opened.plugin && panel.unit === unit)
      if (!isUnchanged(initial, own === undefined ? undefined : draftOf(own, unit))) return 'changed'
      try {
        await api.calls(unitPluginsCalls).attachPlugin(org, unit, opened.plugin, inputOf(draft))
      } catch (error) {
        if (!isAnswerLost(error)) throw error
        await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
        return 'notKnown'
      }
      await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
      return undefined
    },
    onSuccess: (stopped) => {
      setStop(stopped)
      if (stopped === undefined) onClose()
    },
    onMutate: () => setStop(undefined),
    retry: false,
  })
  return (
    <PluginSheet title={`${opened.label} · ${text.title}`} onClose={onClose} onSubmit={(event) => { event.preventDefault(); if (!save.isPending) save.mutate() }}>
      <div className="plugin-sheet-field">
        <label htmlFor={every}>{text.interval}</label>
        <select id={every} value={draft.everySeconds} disabled={save.isPending} onChange={(event) => setDraft({ ...draft, everySeconds: Number(event.target.value) })}>
          {intervalsOf(draft).map((seconds) => {
            const { unit: measure, count } = everyOf(seconds)
            return <option key={seconds} value={seconds}>{t.unitPlugins.panel.every[measure](count)}</option>
          })}
        </select>
      </div>
      <label className="plugin-sheet-field plugin-sheet-check">
        <input type="checkbox" checked={draft.marks} disabled={save.isPending} onChange={(event) => setDraft({ ...draft, marks: event.target.checked })} />
        <span>{text.mark}</span>
      </label>
      {stop === undefined ? null : <p role="alert">{t.unitPlugins.write[stop]}</p>}
      {save.error === null ? null : <p role="alert">{writeFailureText(t, text.failed, save.error)}</p>}
      <div className="plugin-sheet-buttons">
        <button className="btn primary" disabled={save.isPending}>{text.save}</button>
        <button type="button" className="btn" onClick={onClose} disabled={save.isPending}>{t.unitPlugins.attach.cancel}</button>
      </div>
    </PluginSheet>
  )
}
