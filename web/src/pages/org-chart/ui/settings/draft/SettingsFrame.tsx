import { useId, type KeyboardEvent, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import '@/i18n/areas/teamSettings'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import './teamSettings.css'

/** The name of what is set, and the ways out: back to the chart on a phone, and the cross. */
export function SettingsHead({ title, place, leave }: { title: string; place?: string; leave: () => void }) {
  const { t: { teamSettings: words } } = useI18n()
  return <header>
    <IconButton className="team-back" icon="back" label={words.back} onClick={leave} />
    <div><h2>{title}</h2>{place !== undefined && <small>{place}</small>}</div>
    <IconButton icon="close" label={words.close} onClick={leave} />
  </header>
}

const tabs = ['basics', 'agents'] as const
export type SettingsTab = typeof tabs[number]

interface TabsProps {
  title: string
  tab: SettingsTab
  setTab: (tab: SettingsTab) => void
  /** Whether what is shown stays when the tab changes. Otherwise each tab begins anew, at its top. */
  isKept?: boolean
  children: ReactNode
}

/** The pages of the settings, one tab each, and the page that is open. */
export function SettingsTabs({ title, tab, setTab, isKept, children }: TabsProps) {
  const { t: { teamSettings: words } } = useI18n()
  const id = useId()
  const select = (event: KeyboardEvent) => {
    const { key } = event
    const next = key === 'Home' ? 'basics' : key === 'End' ? 'agents' :
      ['ArrowRight', 'ArrowLeft'].includes(key) ? tab === 'basics' ? 'agents' : 'basics' : undefined
    if (next) {
      event.preventDefault()
      setTab(next)
      document.getElementById(id + next)?.focus()
    }
  }
  return <>
    <div className="team-tabs" role="tablist" aria-label={title}>
      {tabs.map((one) => <PlainButton look="bare" key={one} id={id + one} role="tab"
        aria-controls={id} aria-selected={tab === one} tabIndex={tab === one ? 0 : -1}
        onKeyDown={select} onClick={() => setTab(one)}>
        <Icon name={one === 'basics' ? 'settings' : 'agent'} />{words[one]}
      </PlainButton>)}
    </div>
    <div key={isKept ? undefined : tab} className="team-content" id={id} role="tabpanel" aria-labelledby={id + tab}>{children}</div>
  </>
}
