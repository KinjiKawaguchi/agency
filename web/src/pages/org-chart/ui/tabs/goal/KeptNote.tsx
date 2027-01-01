import { useI18n } from '@/i18n'
import '@/i18n/areas/unitPlugins'
import './goal.css'

/** Says over numbers that are kept from an earlier read when they were read, and that they cannot be read now: the words of a plugin's kept answer in the same tab. */
export function KeptNote({ from }: { from: number | undefined }) {
  const { t, fmt } = useI18n()
  return from === undefined ? null : <p className="muted unit-goal-scope" role="status">{t.unitPlugins.panel.stale(fmt.dateTime(new Date(from).toISOString()))}</p>
}
