import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Command } from '@/shared/ui/command'
import { Info } from '@/shared/ui/info'
import { Trouble } from '../parts/Trouble'
import '@/i18n/areas/settingsNotices'

/** A short line under a row, and the whole sentence behind its ⓘ when the line does not say it all. */
export interface NoteWords {
  what: string
  more?: string
  command?: string
  isTrouble?: boolean
}

/** The notes without those that say again what one before them says. */
export const withoutRepeats = (notes: readonly NoteWords[]): readonly NoteWords[] =>
  notes.filter((note, at) => notes.findIndex((other) => other.what === note.what && other.more === note.more) === at)

export function Note({ note, role }: { note: NoteWords; role?: 'status' }): ReactNode {
  const { t } = useI18n()
  if (note.isTrouble === true) {
    return (
      <p className="signers-note">
        <Trouble what={note.what}>{note.more}</Trouble>
      </p>
    )
  }
  return (
    <p className="signers-note" role={role}>
      {note.what}
      {note.more === undefined ? null : (
        <Info label={t.settingsNotices.more(note.what)}>
          {note.more}
          {note.command === undefined ? null : <Command>{note.command}</Command>}
        </Info>
      )}
    </p>
  )
}
