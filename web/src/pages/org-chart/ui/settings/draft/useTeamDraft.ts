import { useMemo, useState } from 'react'
import { useI18n } from '@/i18n'
import '@/i18n/areas/teamSettings'
import { draftOrg, newOrgId, undoChange, type DraftFacts, type OrgChange } from '../../../model/draft'
import { useGuard, validName } from './inputs'

export interface TeamSettingsProps {
  base: Parameters<typeof draftOrg>[0]
  at: string
  facts?: DraftFacts
  unit: string
  changes: readonly OrgChange[]
  onChange: (changes: readonly OrgChange[]) => void
  onClose: () => void
  onCheck?: () => void
  onMember?: (member: string, unit: string | undefined) => void
}

export type Editor = ReturnType<typeof useTeamDraft>
export type Unit = NonNullable<Editor['org']['units']>[number]

/** The chart owns the ordered changes. Replacing a field never drops a later edit without replaying it. */
export function useTeamDraft({ base, at, facts, changes, onChange, unit, onClose, onMember }: TeamSettingsProps) {
  const { t: { teamSettings: words } } = useI18n()
  const [error, setError] = useState<string>()
  const [asking, ask] = useState(false)
  const [incoming] = useState(changes)
  const [name, setName] = useState<string>()
  const draft = useMemo(() => draftOrg(base, changes, at, facts), [base, changes, at, facts])
  const org = draft.definition
  const previous = base.definition.units?.find((one) => one.id === unit)
  const current = org.units?.find((one) => one.id === unit)
  const dirty = name !== undefined || incoming.length !== changes.length || changes.some((edit, i) => edit !== incoming[i])
  useGuard(dirty || changes.length > 0)
  const save = (next: readonly OrgChange[]) => {
    try {
      draftOrg(base, next, at, facts)
    } catch {
      setError(words.failed)
      return false
    }
    setError(undefined)
    onChange(next)
    return true
  }
  const undo = (index: number) => {
    const result = undoChange(base, changes, index, facts)
    if (!result.ok) return setError(words.conflict)
    if (changes[index]?.kind === 'renameTeam') setName(undefined)
    save(result.changes)
  }
  const put = (edit: OrgChange, original = false) => {
    const field = ['renameTeam', 'setHead', 'moveTeam', 'setTeamNode'].includes(edit.kind)
    const index = field ? changes.findLastIndex((one) => one.id === edit.id && one.kind === edit.kind) : -1
    if (original && previous) {
      if (index >= 0) undo(index)
      return true
    }
    return save(index < 0 ? [...changes, edit] : changes.map((one, i) => i === index ? edit : one))
  }
  const idFor = (kind: 'team' | 'agent', label: string) => newOrgId(base.definition, changes, kind, label, Math.floor(Math.random() * 36 ** 4), facts?.pastIds)
  const invalidName = current !== undefined && name !== undefined && !validName(name)
  const leave = () => invalidName ? ask(true) : onClose()
  const discard = () => {
    onChange(incoming)
    onClose()
  }
  return { base, changes, org, rows: draft.rows, current, previous, error, put, undo, idFor, words, name, invalidName, setName, leave, asking, ask, discard, canDiscard: dirty, onMember }
}
