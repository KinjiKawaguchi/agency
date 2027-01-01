import type { ReactNode } from 'react'
import { useI18n } from '../i18n'
import { LaterInfo } from './LaterInfo'
import '../i18n/areas/part'

/** The ⓘ after the title of a part. */
export function PartAbout({ title, children }: { title: string; children: ReactNode }) {
  const { t } = useI18n()
  return <LaterInfo label={t.part.about(title)}>{children}</LaterInfo>
}
