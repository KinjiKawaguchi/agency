import { useState, type CSSProperties } from 'react'
import type { ChartMember, OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Face } from '@/people/Face'
import { PlainButton } from '@/shared/ui/plain-button'
import { placeRowsOf, type PlaceRow, type Post } from '../../model/placeRows'
import '@/i18n/areas/whoCard'

const MOST_FACES = 4
const kindOf = (member: ChartMember) => (member.kind === 'agent' ? 'agent' : 'human')

/** The faces of who else is there, and how many more. Their names are its title. */
function Mates({ mates }: { mates: PlaceRow['mates'] }) {
  const { t } = useI18n()
  if (mates.length === 0) return null
  const names = mates.map(({ label }) => label).join(', ')
  return (
    <span className="who-place-mates" title={names}>
      {mates.slice(0, MOST_FACES).map((mate) => (
        <Face key={mate.id} label={mate.label} kind={kindOf(mate)} size="xs" />
      ))}
      {mates.length > MOST_FACES ? <small>{t.whoCard.mates(mates.length - MOST_FACES)}</small> : null}
      <span className="sr-only">{names}</span>
    </span>
  )
}

/** They themselves at the end of a branch, and what they are there. */
function Self({ member, post }: { member: ChartMember; post: Post }) {
  const text = useI18n().t.whoCard
  const words = [...(post.place === undefined ? [] : [text[post.place]]), ...(post.isHead ? [text.head] : [])]
  return (
    <span className="who-place-name">
      <Face label={member.label} kind={kindOf(member)} size="xs" />
      <b>{member.label}</b>
      {words.length === 0 ? null : <small>{text.post(words)}</small>}
    </span>
  )
}

/** The branch of the org chart someone stands on, from the top down, with who else is in their unit. */
export function Place({ chart, member }: { chart: OrgChart; member: ChartMember }) {
  const { t } = useI18n()
  const [isWhole, setWhole] = useState(false)
  return (
    <ol className="who-place" aria-label={t.whoCard.place}>
      {placeRowsOf(chart, member, isWhole).map(({ key, depth, up, name, left, post, mates }) => (
        <li key={key} style={{ '--depth': depth, '--up': up } as CSSProperties} aria-current={post === undefined ? undefined : 'true'}>
          {post !== undefined ? (
            <Self member={member} post={post} />
          ) : left !== undefined ? (
            <PlainButton look="bare" className="who-place-left" title={left.join(' › ')} onClick={() => setWhole(true)}>
              {t.whoCard.levels(left.length)}
            </PlainButton>
          ) : (
            <span className="who-place-name">
              {depth === 0 ? <Icon name="org" /> : null}
              <span>{name}</span>
            </span>
          )}
          <Mates mates={mates} />
        </li>
      ))}
    </ol>
  )
}
