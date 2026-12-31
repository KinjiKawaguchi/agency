import '@/i18n/areas/heldApproval'
import '@/i18n/areas/requestParts'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import type { HeldChange } from '@/entities/root-change'
import type { HeldNames } from '@/entities/root-change-wording'
import { printable } from '@/shared/printable'
import './changeCard.css'

/** The kinds whose `member` is whom the change is about: the one who joins, or whose device it is. */
const ABOUT_A_MEMBER: ReadonlySet<string | undefined> = new Set(['addMember', 'addDevice', 'removeDevice', 'renameDevice'])

interface ChangeCardProps {
  change: HeldChange
  names: HeldNames
  orgLabel: string
}

/**
 * What a held change holds, as the node gives it: the member it is about, and its fields. Nothing is on it that the node does not say, such as who asked for the change: it stands over what is
 * signed. Every field as it came is on the sheet that approves it (HeldApprovalSheet).
 */
export function ChangeCard({ change, names, orgLabel }: ChangeCardProps) {
  const { t } = useI18n()
  const words = t.heldApproval.fields
  const { org, kind, member, label, device, team, epic, kpi, replaces, unit, value, by, weeklyBudgetUsd, newKpi } = change
  const isJoining = kind === 'addMember'
  const name = isJoining ? (label ?? member) : member
  const kpiName = (id: string | undefined): string | undefined => (id === undefined ? undefined : (names.kpi(org, id) ?? id))
  const rows: readonly (readonly [string, string | undefined])[] = [
    [t.requestParts.addedTo, isJoining || kind === 'claimSeat' ? orgLabel : undefined],
    [words.device, device],
    [words.label, isJoining ? undefined : label],
    [words.team, team === undefined ? undefined : (names.team(org, team) ?? team)],
    [words.epic, epic],
    [words.unit, unit === undefined ? undefined : (names.unit(org, unit) ?? unit)],
    [words.replaces, kpiName(replaces)],
    [words.kpi, newKpi?.label ?? kpiName(kpi)],
    [words.value, value],
    [words.by, by],
    [words.weeklyBudgetUsd, weeklyBudgetUsd?.toString()],
  ]
  const shown = rows.filter((row): row is readonly [string, string] => row[1] !== undefined)
  const isAboutMember = ABOUT_A_MEMBER.has(kind) && name !== undefined
  if (!isAboutMember && shown.length === 0) return null
  return (
    <div className="change-card">
      {isAboutMember ? (
        <div className="change-who">
          <WhoFace who={{ name: printable(name), kind: 'human' }} size="lg" />
          <span>
            <b>{printable(name)}</b>
            {isJoining && member !== undefined && member !== name ? <small>{printable(member)}</small> : null}
          </span>
        </div>
      ) : null}
      {shown.length === 0 ? null : (
        <dl>
          {shown.map(([word, said]) => (
            <div key={word}>
              <dt>{word}</dt>
              <dd>{printable(said)}</dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  )
}
