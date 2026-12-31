import { useEffect } from 'react'
import { createPortal } from 'react-dom'
import { useI18n } from '@/i18n'
import { entriesOf } from '@/rootchange/draft/change'
import { TeamsBelow } from '../settings/draft/TeamsBelow'
import { DraftBar } from './DraftBar'
import { useDraft } from './localDraft'
import '@/i18n/areas/chartEdit'

interface Props {
  element: HTMLElement
  stale: boolean
  check: () => void
  /** The name that began the draft, until it is in it. */
  first: string | undefined
  taken: () => void
}

/** The teams at the top as the draft has them, in the settings of the organization, with the bar that leads to the approval. */
export function OrgPort({ element, stale, check, first, taken }: Props) {
  const { definition, changes, rows, error, idFor, put, undo } = useDraft()
  const { t: { chartEdit: words } } = useI18n()
  const units = entriesOf(definition.units)
  const add = (label: string) => put({ kind: 'addTeam', id: idFor('team', label), label })
  useEffect(() => {
    if (first === undefined || stale) return
    add(first)
    taken()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [first, stale])
  const notice = stale ? words.stale : error
  const page = element.closest('.team-settings')
  return <>
    {createPortal(<>
      {notice && <p className="chart-issue" role="alert">{notice}</p>}
      {!stale && <TeamsBelow teams={units.filter((one) => one.parent === undefined)} add={add}
        taken={(label) => units.some((one) => one.label === label)}
        undoOf={(id) => {
          const change = changes.find((edit) => edit.kind === 'addTeam' && edit.id === id)
          return change && (() => { undo(change) })
        }} />}
    </>, element)}
    {page && createPortal(<DraftBar count={rows.length} check={check} />, page)}
  </>
}
