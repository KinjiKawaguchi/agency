import { lazy, Suspense, useContext, type ReactNode } from 'react'
import { useNavigate } from '@tanstack/react-router'
import type { OrgChart } from '@/api/clientApi'
import { ApiError } from '@/api/errors'
import { askAgain } from '@/shared/lib/loading'
import { createPortal } from 'react-dom'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Editing } from '../tree/Editable'
import { AgentSettings, TeamSettings } from '../settings/draft/lazy'
import { DraftBar } from './DraftBar'
import { OrgPort } from './OrgPort'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartEdit'
import './settingsPort.css'

const TalkSettings = lazy(() => askAgain(() => import('../settings/UnitSettings')).then(module => ({ default: module.TalkSettings })))

/** A failed base read needs an exit in the page itself when the chart is off screen. */
export function BaseNotice({ children, leave, chart, failure }: { children: ReactNode; leave: () => void; chart?: OrgChart; failure: unknown }) {
  const editing = useContext(Editing)
  const panel = editing?.panel
  const { t } = useI18n()
  if (!panel) return children
  const unsupported = !editing?.canWait && failure instanceof ApiError && [404, 405, 501].includes(failure.status)
  return createPortal(<div className="settings-notice">{children}
    {unsupported && panel.kind === 'team' && chart && editing?.org === chart.org && <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}>
      <TalkSettings org={chart.org} chart={chart} unit={panel.id} />
    </Suspense>}
    <PlainButton look="outline" onClick={leave}>{t.chartEdit.doneSettings}</PlainButton>
  </div>, panel.element)
}

export function SettingsPort({ check, stale }: { check: () => void; stale: boolean }) {
  const { base, changes, rows, definition, error, update } = useDraft()
  const navigate = useNavigate()
  const editing = useContext(Editing)
  const { t: { chartEdit: words } } = useI18n()
  const panel = editing?.panel
  if (!panel || !editing || editing.org !== definition.org) return null
  if (!editing.roots.includes(definition.org)) return <BaseNotice failure={undefined} leave={() => editing.choose()}>{words.unavailable}</BaseNotice>
  if (panel.kind === 'org') return <OrgPort element={panel.element} stale={stale} check={check} first={editing.first} taken={editing.taken} />
  const team = panel.kind === 'team'
  const active = team ? base.definition.units : base.definition.agents
  const missing = !active?.some(item => item.id === panel.id)
  const close = () => editing.choose(definition.org)
  const common = { base, changes, onChange: update, at: base.definition.at }
  const openMember = (member: string, unit: string | undefined) => {
    close()
    void navigate({ to: '/org/{-$org}/{-$unit}', params: { org: definition.org, unit }, search: { person: member } })
  }
  const checkPanel = () => {
    const invalid = panel.element.querySelector<HTMLElement>('[aria-invalid="true"]')
    if (invalid) invalid.focus()
    else check()
  }
  const shown = !stale && !missing
  const notice = stale ? words.stale : missing ? words.unavailable : error
  return createPortal(<>
    {notice && <p className="chart-issue" role="alert">{notice}</p>}
    {shown && <Suspense fallback={<Loading><Skeleton kind="title" /></Loading>}>
      {team ? <TeamSettings key={panel.id} {...common} unit={panel.id} onClose={close} onMember={openMember} onCheck={check} />
        : <AgentSettings key={panel.id} {...common} agent={panel.id} />}
    </Suspense>}
    {(!team || !shown) && <div className="settings-actions">
      {team && <IconButton icon="close" label={words.doneSettings} onClick={close} />}
      <DraftBar count={rows.length} check={checkPanel} />
    </div>}
  </>, panel.element)
}
