import { useI18n } from '../../../i18n'
import { wideFlagsOf, type BackgroundModel, type ExplanationModel } from './model'
import { PartView } from './PartViews'

function Background({ background }: { background: BackgroundModel }) {
  const { t } = useI18n()
  const text = t.desk.inbox.explanation
  const rows = [
    { id: 'about', heading: text.about, body: background.about },
    { id: 'whyNow', heading: text.whyNow, body: background.whyNow },
    { id: 'ifNobodyDecides', heading: text.ifNobodyDecides, body: background.ifNobodyDecides },
  ].filter((row) => row.body !== undefined)
  if (rows.length === 0 && background.terms.length === 0) return null
  return (
    <section className="inbox-exp-background" aria-label={text.background}>
      <p className="inbox-exp-title">{text.background}</p>
      <dl>
        {rows.map((row) => (
          <div key={row.id}>
            <dt>{row.heading}</dt>
            <dd className="inbox-post-text">{row.body}</dd>
          </div>
        ))}
        {background.terms.length === 0 ? null : (
          <div>
            <dt>{text.terms}</dt>
            <dd>
              <dl className="inbox-exp-terms">
                {background.terms.map((entry, index) => (
                  <div key={index}>
                    <dt>{entry.term}</dt>
                    <dd className="inbox-post-text">{entry.meaning}</dd>
                  </div>
                ))}
              </dl>
            </dd>
          </div>
        )}
      </dl>
    </section>
  )
}

interface ExplanationViewProps {
  model: ExplanationModel
  /** Who wrote the request: the parts are theirs, and a caution is told as theirs. */
  author: string
  /** The explanation was replaced after the viewer opened the request, and what changed has not been read. */
  isChanged: boolean
  onReadChange: () => void
}

/** What the request's author wrote to be read by someone who knows nothing of the team: the summary, the background and the parts. It is the body of the first post. */
export function ExplanationView({ model, author, isChanged, onReadChange }: ExplanationViewProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.explanation
  const alone = wideFlagsOf(model.parts)
  return (
    <div className="inbox-explanation">
      {isChanged ? (
        <p className="inbox-exp-changed" role="status">
          <span>{text.changed}</span>
          <button type="button" className="btn quiet" onClick={onReadChange}>
            {text.changedRead}
          </button>
        </p>
      ) : null}
      {model.summary === undefined ? null : <p className="inbox-exp-summary">{model.summary}</p>}
      <Background background={model.background} />
      {model.parts.length === 0 ? null : (
        <div className="inbox-exp-parts">
          {model.parts.map((part, index) => (
            <PartView key={index} part={part} author={author} isAlone={alone[index] === true} />
          ))}
        </div>
      )}
    </div>
  )
}
