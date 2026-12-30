import '@/i18n/areas/oneByOne'
import { useEffect } from 'react'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { useToast } from '@/shared/Toasts'

/** That answers were not sent, by the title of the one, or by how many. */
export function unsentWords(words: Messages['oneByOne'], titles: readonly string[]): string {
  const [first] = titles
  return titles.length === 1 && first !== undefined ? words.unsent(first) : words.unsentMany(titles.length)
}

/** Says once, over the page, that the answers to these requests were not sent. */
export function UnsentNotice({ titles }: { titles: readonly string[] }) {
  const { t } = useI18n()
  const toast = useToast()
  useEffect(() => toast(unsentWords(t.oneByOne, titles)), [titles])
  return null
}
