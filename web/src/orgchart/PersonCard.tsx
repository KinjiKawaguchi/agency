import { useI18n } from '../i18n'
import { Face } from '../people/Face'
import type { Card } from './areas'
import '../i18n/areas/chart'

interface Props {
  card: Card
  /** The label of who they report to, when the node says they report to someone and this is where they sit. */
  reportsTo: string | undefined
}

/** A person or an AI agent in the area they are drawn in: their name, what they are here (the head of this area, or a member), who they report to, and that they head more than one. */
export function PersonCard({ card, reportsTo }: Props) {
  const { t } = useI18n()
  const { member, role } = card
  return (
    <li className={`pc-card${card.isCopy ? ' is-copy' : ''}${member.kind === 'agent' ? ' is-agent' : ''}`} data-anchor={`card:${card.key}`}>
      <Face label={member.label} kind={member.kind === 'agent' ? 'agent' : 'human'} size="md" />
      <span className="pc-name">{member.label}</span>
      <span className="pc-role">{role === undefined ? (member.kind === 'agent' ? t.chart.agent : t.chart.person) : t.chart.roles[role]}</span>
      {role !== undefined && member.kind === 'agent' ? <span className="pc-note">{t.chart.agent}</span> : null}
      {card.headsCount > 1 ? <span className="pc-also">{t.chart.alsoHeads(card.headsCount)}</span> : null}
      {card.sitsIn === undefined ? null : <span className="pc-note">{t.chart.sitsIn(card.sitsIn.label)}</span>}
      {reportsTo === undefined || card.isCopy ? null : <span className="pc-note pc-reports">{t.chart.reportsTo(reportsTo)}</span>}
    </li>
  )
}
