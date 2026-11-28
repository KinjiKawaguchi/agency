import { useI18n } from '../i18n'
import { Face } from '../people/Face'
import { TalkToOrgAgent } from '../talk/TalkTo'
import type { Card } from './areas'
import '../i18n/areas/chart'

interface Props {
  /** The org the chart is of: an agent's "Talk to" names it. */
  org: string
  card: Card
  /** The label of who they report to, when the node says they report to someone and this is where they sit. */
  reportsTo: string | undefined
}

/** A person or an AI agent in the area they are drawn in: their name, what they are here (the head of this area, or a member), who they report to, that they head more than one, and for an agent the node lists, "Talk to". */
export function PersonCard({ org, card, reportsTo }: Props) {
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
      {member.kind === 'agent' ? <TalkToOrgAgent org={org} member={member.id} className="pc-talk" /> : null}
    </li>
  )
}
