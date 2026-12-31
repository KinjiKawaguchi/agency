import '@/i18n/areas/inboxPage'
import type { ComponentType } from 'react'
import type { Me } from '@/api/clientApi'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import { isNarrowed, isSameFrom, needleOf, NO_CONDITIONS, type Conditions } from '../../model/conditions'
import type { SearchAndKindsProps } from './controls/SearchAndKinds'
import { NotLoaded } from './controls/NotLoaded'
import { KindsShape, SearchShape } from '../InboxSkeleton'
import type { Raiser } from './narrow/people'

interface AppliedProps {
  me: Me
  /** Whoever raised the requests that were read: a person in force is shown with their face. */
  raisers: readonly Raiser[]
  conditions: Conditions
  onChange: (next: Conditions) => void
  /** How many requests meet the conditions, and how many there are in all (not known while some team could not be read). */
  shownCount: number | undefined
  allCount: number | undefined
}

/** A place as its chip names it: the org too only for someone who belongs to more than one. */
function placeName(me: Me, key: string): string {
  const [org, team] = key.split('/')
  const orgRef = me.orgs.find((one) => one.id === org)
  if (team === undefined) return orgRef?.label ?? key
  const teamLabel = orgRef?.teams.find((one) => one.id === team)?.label ?? team
  return me.orgs.length > 1 ? `${orgRef?.label ?? org} / ${teamLabel}` : teamLabel
}

/**
 * What is in force, and how many requests are left where the list is narrowed: the words, the places, the people and what waits for another member are chips that take themselves off. The kind has none, as its own button shows it, and
 * neither has the order, which takes nothing out of the list and is told by the dot of its button.
 */
function Applied({ me, raisers, conditions, onChange, shownCount, allCount }: AppliedProps) {
  const { t } = useI18n()
  const text = t.inboxPage
  const isLess = isNarrowed(conditions)
  if (!isLess && !conditions.hasOthers) return null
  const chips = [
    ...(needleOf(conditions.query) === '' ? [] : [{ id: 'query', mark: <Icon name="search" />, label: text.applied.query(conditions.query.trim()), drop: () => onChange({ ...conditions, query: '' }) }]),
    ...conditions.places.map((key) => ({ id: `place:${key}`, mark: <Icon name="org" />, label: placeName(me, key), drop: () => onChange({ ...conditions, places: conditions.places.filter((one) => one !== key) }) })),
    ...conditions.froms.map((from) => ({
      id: `from:${JSON.stringify([from.org, from.team, from.name])}`,
      mark: <WhoFace who={{ name: from.name, kind: raisers.find((one) => isSameFrom(one, from))?.kind }} size="xs" />,
      label: `${placeName(me, `${from.org}/${from.team}`)} / ${from.name}`,
      drop: () => onChange({ ...conditions, froms: conditions.froms.filter((one) => !isSameFrom(one, from)) }),
    })),
    ...(conditions.hasOthers ? [{ id: 'others', mark: <Icon name="clock" />, label: text.others, drop: () => onChange({ ...conditions, hasOthers: false }) }] : []),
  ]
  const inForce = chips.length + (conditions.kind === 'all' ? 0 : 1) + (conditions.sort === 'recent' ? 0 : 1)
  return (
    <div className="inbox-applied" role="group" aria-label={text.applied.label}>
      <div className="inbox-applied-chips">
        {chips.map((chip) => (
          <PlainButton key={chip.id} look="bare" className="inbox-achip" data-query={chip.id === 'query' || undefined} aria-label={text.applied.drop(chip.label)} onClick={chip.drop}>
            {chip.mark}
            <span className="inbox-achip-name">{chip.label}</span>
            <Icon name="close" />
          </PlainButton>
        ))}
        {inForce > 1 ? (
          <PlainButton look="ghost" onClick={() => onChange(NO_CONDITIONS)}>
            {text.applied.clear}
          </PlainButton>
        ) : null}
      </div>
      {/* With nothing to show, the list below says so in its heading: the line stays a status for a screen reader and is not drawn twice. */}
      {isLess && shownCount !== undefined ? (
        <span className={shownCount === 0 ? 'inbox-results sr-only' : 'inbox-results'} role="status">
          {shownCount === 0 ? text.applied.none : allCount === undefined ? text.applied.matching(shownCount) : text.applied.results(shownCount, allCount)}
        </span>
      ) : null}
    </div>
  )
}

interface InboxTopProps extends AppliedProps {
  /** The search and the kinds, once their files are here. */
  SearchAndKinds: ComponentType<SearchAndKindsProps> | undefined
  /** How many times in a row the files did not come. */
  failures: number
  onTryAgain: () => void
  /** Goes through what the list shows one after another; none where fewer than two wait. */
  onStart: SearchAndKindsProps['onStart']
  /** A pointer came to the place of the controls, while it is held for them. */
  onPointerEnter?: (() => void) | undefined
}

/**
 * What narrows the inbox and is always in view: the search, the kinds, and what is in force. What is in force stands with the list from its first draw, as an org that was chosen is kept between
 * visits; the search and the kinds are shapes of their size until their files are here.
 */
export function InboxTop({ SearchAndKinds, failures, onTryAgain, onPointerEnter, onStart, ...applied }: InboxTopProps) {
  return (
    <div className="inbox-top" onPointerEnter={onPointerEnter}>
      {SearchAndKinds === undefined ? (
        <>
          {failures > 0 ? <NotLoaded failures={failures} onTryAgain={onTryAgain} /> : <SearchShape />}
          <KindsShape reserveRun={onStart !== undefined} />
        </>
      ) : (
        <SearchAndKinds conditions={applied.conditions} onChange={applied.onChange} onStart={onStart} />
      )}
      <Applied {...applied} />
    </div>
  )
}
