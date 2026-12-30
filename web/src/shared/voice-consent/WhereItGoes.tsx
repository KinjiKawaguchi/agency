import { useI18n } from '@/i18n'
import '@/i18n/areas/voiceConsent'
import { Icon } from '@/icons/Icon'
import './whereItGoes.css'

const Waves = () => (
  <span className="hear-waves">
    <i />
    <i />
    <i />
    <i />
    <i />
  </span>
)

/** Where the speech goes, as it goes: out of the browser to the company, and back into the field as text. */
export function WhereItGoes({ company }: { company: string }) {
  const { t } = useI18n()
  const text = t.voiceConsent
  return (
    <div className="hear" role="img" aria-label={text.picture(company)}>
      <span className="hear-end">
        <span className="hear-field">
          <span>{text.said}</span>
          <i>
            <Icon name="mic" />
          </i>
        </span>
        <small>{text.here}</small>
      </span>
      <span className="hear-way">
        <span data-lane="out">
          <small>{text.speech}</small>
          <b>
            <Waves />
          </b>
        </span>
        <span data-lane="back">
          <small>{text.text}</small>
          <b>{text.letter}</b>
        </span>
      </span>
      <span className="hear-end">
        <span className="hear-cloud">
          <svg viewBox="0 0 48 32" aria-hidden="true">
            <path d="M14 28a9 9 0 0 1-1.200-17.900A12 12 0 0 1 35.600 12 8.100 8.100 0 0 1 36 28z" />
          </svg>
          <Waves />
        </span>
        <small>{company}</small>
      </span>
    </div>
  )
}
