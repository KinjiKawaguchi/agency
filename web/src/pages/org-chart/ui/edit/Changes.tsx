import type { OrgDefinition } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { DraftRow, OrgChange } from '@/rootchange/draft'
import { printable } from '@/shared/printable'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartReview'
import '@/i18n/areas/chartEdit'

const marks = ['added', 'moved', 'changed', 'crossedOut'] as const

function Mark({ mark }: { mark: DraftRow['mark'] }) {
  if (mark === 'moved' || mark === 'crossedOut') return <span aria-hidden="true">{mark === 'moved' ? '→' : '−'}</span>
  return <Icon name={mark === 'added' ? 'add' : 'edit'} />
}

export function Counts() {
  const { rows } = useDraft()
  const { t } = useI18n()
  const w = t.chartReview
  return <div className="review-sum">
    {marks.map((mark) => {
      const count = rows.filter((row) => row.mark === mark).length
      return count ? <span key={mark} data-mark={mark}><Mark mark={mark} />{w.amount(w[mark], count)}</span> : null
    })}
  </div>
}

function teamOf(before: OrgDefinition, after: OrgDefinition, change: OrgChange) {
  switch (change.kind) {
    case 'renameTeam':
    case 'setTeamNode':
    case 'removeBrowserAccess':
    case 'endDelegation':
    case 'deleteEmptyTeam':
    case 'setHead': return change.id
    case 'setAgentJob': return after.agents?.find(agent => agent.id === change.id)?.unit
    case 'moveTeam':
    case 'addTeam': return change.parent
    case 'moveAgent':
    case 'addAgent':
    case 'addSeat': return change.unit
    case 'renameSeat': return before.seats?.find((seat) => seat.id === change.id)?.unit
    case 'takeOut': return before.agents?.find((agent) => agent.id === change.id)?.unit
  }
}

function After() {
  const { t } = useI18n()
  const { changes, definition } = useDraft()
  const w = t.chartReview
  const notes = changes.flatMap((change) => {
    if (change.kind === 'addAgent') return w.start(printable(change.label))
    if (change.kind === 'addSeat') return w.invite(printable(change.label))
    if (change.kind === 'setTeamNode') {
      const team = definition.units?.find(item => item.id === change.id)
      return team ? w.run(printable(team.label), printable(change.node)) : []
    }
    if (change.kind === 'setAgentJob' || change.kind === 'takeOut') {
      const agent = definition.agents?.find((item) => item.id === change.id)
      const name = printable(agent?.label ?? change.id)
      return change.kind === 'setAgentJob' ? w.nextStart(name) : w.tasks(name)
    }
    return []
  })
  if (!notes.length) return null
  return <section className="review-after">
    <h3><Icon name="clock" />{w.after}</h3>
    {notes.map((text, index) => <p key={index}>{text}</p>)}
  </section>
}

function Detail({ row, drop, browser }: { row: DraftRow; browser: boolean; drop: (() => void) | undefined }) {
  const { locale, t } = useI18n()
  const { mark } = row
  return <li>
    <span className="review-mark" data-mark={mark} role="img" aria-label={t.chartReview[mark]}><Mark mark={mark} /></span>
    <div>
      <span>{row.change.kind === 'addSeat' && <i className="review-seat"><Icon name="person" /></i>}{row[locale]}</span>
      {!browser && row.needsHardware && <small><Icon name="key" />{t.chartEdit.hardware}</small>}
    </div>
    {drop && <IconButton label={t.chartEdit.undo(row.change.id)} icon="close" onClick={drop} />}
  </li>
}

export function Changes({ close, browser }: { browser: boolean; close: (() => void) | undefined }) {
  const { base, rows, definition, undo } = useDraft()
  const teamFor = (row: DraftRow) => teamOf(base.definition, definition, row.change)
  const groups = new Set(rows.map(teamFor))
  const label = (team?: string) => team === undefined ? definition.label
    : definition.units?.find(item => item.id === team)?.label ?? base.definition.units?.find(item => item.id === team)?.label ?? team
  return <>
    {[...groups].map((team) => (
      <section key={team === undefined ? 'org' : 'unit-' + team}>
        <h3><Icon name="org" />{printable(label(team))}</h3>
        <ul>{rows.filter((row) => teamFor(row) === team).map(row => <Detail browser={browser} key={JSON.stringify(row.change)} row={row}
          drop={close && (() => { undo(row.change); close() })} />)}</ul>
      </section>
    ))}
    <After />
  </>
}
