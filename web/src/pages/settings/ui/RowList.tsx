import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Skeleton } from '@/shared/Skeleton'
import { GROUPS, HEADED } from './rows'
import type { GroupId, SettingsContext, SettingsRow } from '../model/row'
import '@/i18n/areas/settingsScreen'

interface RowListProps {
  rows: readonly SettingsRow[]
  context: SettingsContext
  /** The id of the open row. */
  open: string | undefined
  /** Until it is known who the viewer is, the groups are drawn with a bar where the rows will be. */
  isLoading: boolean
  onSelect: (row: string) => void
}

function Heading({ group }: { group: GroupId }) {
  const { t } = useI18n()
  const headed = HEADED.find((one) => one === group)
  if (headed === undefined) return null
  return <h2 className="settings-group-title">{t.settingsScreen.groups[headed]}</h2>
}

/** The groups and their rows: a row says its name and, at its end, what it holds. */
export function RowList({ rows, context, open, isLoading, onSelect }: RowListProps) {
  const { t } = useI18n()
  const text = t.settingsScreen
  if (isLoading) {
    return (
      <div role="status" aria-busy="true">
        <span className="sr-only">{text.loading}</span>
        {GROUPS.map((group) => (
          <div className="settings-group" key={group}>
            <Heading group={group} />
            <Skeleton kind="box" />
          </div>
        ))}
      </div>
    )
  }
  return (
    <>
      {GROUPS.map((group) => {
        const inGroup = rows.filter((row) => row.group === group)
        if (inGroup.length === 0) return null
        return (
          <div className="settings-group" key={group}>
            <Heading group={group} />
            <div className={group === 'account' ? 'settings-account' : 'settings-rows'}>
              {inGroup.map((row) => (
                <button key={row.id} type="button" className="settings-row" aria-current={open === row.id ? 'true' : undefined} onClick={() => onSelect(row.id)}>
                  {row.Lead === undefined ? <Icon name={row.icon} /> : <row.Lead />}
                  <span className="settings-row-title">{row.title(t)}</span>
                  <span className="settings-value">
                    <row.Value context={context} />
                    <span aria-hidden="true">›</span>
                  </span>
                </button>
              ))}
            </div>
          </div>
        )
      })}
    </>
  )
}
