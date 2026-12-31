import { useRef, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { Panel } from '@/api/calls/unitPlugins'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { draftOf } from './settingsDraft'
import '@/i18n/areas/unitPlugins'

const settings = onDemand(() => import('./PluginSettings').then((module) => module.PluginSettings))
const question = onDemand(() => import('./DetachQuestion').then((module) => module.DetachQuestion))

interface Props {
  org: string
  unit: string
  panel: Panel
  chart: OrgChart
}

/**
 * The way to change a plugin attached to the unit: the button of its settings, which hold the way to take it away. One whose attachment the node did not give back has no settings, as a
 * save would drop what it holds, and is only taken away.
 */
export function PluginChange({ org, unit, panel, chart }: Props) {
  const { t } = useI18n()
  const text = t.unitPlugins
  const button = useRef<HTMLButtonElement>(null)
  // The panel the settings were opened on: a save is checked against it, not against what the panel is by then.
  const [opened, setOpened] = useState<Panel>()
  const [isSending, setSending] = useState(false)
  // The question stays in the tree once it was asked, so that it can close as smoothly as it opened.
  const [asked, setAsked] = useState<'never' | 'open' | 'closed'>('never')
  const draft = opened === undefined ? undefined : draftOf(opened, unit)
  const toggle = (): void => {
    if (!isSending) setOpened(opened === undefined ? panel : undefined)
  }
  return (
    <>
      {draftOf(panel, unit) === undefined ? (
        <PlainButton look="ghost" onClick={() => setAsked('open')}>
          {text.attach.remove}
        </PlainButton>
      ) : (
        <IconButton ref={button} icon="settings" label={text.settings.openFor(panel.label)} aria-expanded={opened !== undefined} onClick={toggle} />
      )}
      {opened === undefined || draft === undefined ? null : (
        <OnDemandPart source={settings} shape={null} around={(standing) => <div className="unit-plugin-standing">{standing}</div>}>
          {(PluginSettings) => (
            <PluginSettings
              org={org}
              unit={unit}
              opened={opened}
              draft={draft}
              button={button}
              isSending={isSending}
              onSending={setSending}
              onClose={() => setOpened(undefined)}
              onRemove={() => {
                setOpened(undefined)
                setAsked('open')
              }}
            />
          )}
        </OnDemandPart>
      )}
      {asked === 'never' ? null : (
        <OnDemandPart source={question} shape={null} around={(standing) => <div className="unit-plugin-standing">{standing}</div>}>
          {(DetachQuestion) => <DetachQuestion org={org} unit={unit} plugin={panel.plugin} label={panel.label} chart={chart} isOpen={asked === 'open'} onClose={() => setAsked('closed')} />}
        </OnDemandPart>
      )}
    </>
  )
}
