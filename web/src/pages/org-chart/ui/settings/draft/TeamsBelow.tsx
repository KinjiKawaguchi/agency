import { useI18n } from '@/i18n'
import '@/i18n/areas/teamSettings'
import { IconButton } from '@/icons/IconButton'
import { Nothing, Part } from '@/shared/Part'
import { printable } from '@/shared/printable'
import { Changed, Pick } from './Choice'

interface Props {
  teams: readonly { id: string; label: string }[]
  /** Adds a team under the ones listed. Left out for who may not. */
  add?: ((label: string) => boolean) | undefined
  taken?: (label: string) => boolean
  /** Takes back a team that was only added in the draft; nothing for one that is there. */
  undoOf?: (id: string) => (() => void) | undefined
}

/** The teams right below a team, or below the organization itself. */
export function TeamsBelow({ teams, add, taken, undoOf }: Props) {
  const { t: { teamSettings: words } } = useI18n()
  return <Part title={words.below} icon="org-chart"
    end={add && <Pick title={words.addTeam} options={[]} create="team" {...(taken && { taken })} add={add} />}>
    {teams.length === 0 ? <Nothing icon="org-chart">{words.noTeams}</Nothing> :
      <ul className="team-list">{teams.map((one) => {
        const name = printable(one.label)
        const undo = undoOf?.(one.id)
        return <li key={one.id}>
          <span>{name}</span>
          {undo && <><Changed /><IconButton icon="undo" label={words.undoAdd(name)} onClick={undo} /></>}
        </li>
      })}</ul>}
  </Part>
}
