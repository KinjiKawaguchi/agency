import '@/i18n/areas/requestText'
import { useI18n } from '@/i18n'
import { LinkedText } from '@/links/LinkedText'
import { wideFlagsOf, type BackgroundModel, type ExplanationModel } from '../model/model'
import { PageFrame } from './page/PageFrame'
import { PartView } from './PartViews'
import './explanation.css'

function Background({ background }: { background: BackgroundModel }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  const rows = [
    { id: 'about', heading: text.about, body: background.about },
    { id: 'whyNow', heading: text.whyNow, body: background.whyNow },
    { id: 'ifNobodyDecides', heading: text.ifNobodyDecides, body: background.ifNobodyDecides },
  ].flatMap((row) => (row.body === undefined ? [] : [{ ...row, body: row.body }]))
  if (rows.length === 0 && background.terms.length === 0) return null
  return (
    <section className="inbox-exp-background" aria-label={text.background}>
      <p className="inbox-exp-title">{text.background}</p>
      <dl>
        {rows.map((row) => (
          <div key={row.id}>
            <dt>{row.heading}</dt>
            <dd className="inbox-post-text">
              <LinkedText text={row.body} />
            </dd>
          </div>
        ))}
        {background.terms.length === 0 ? null : (
          <div>
            <dt>{text.terms}</dt>
            <dd>
              <dl className="inbox-exp-terms">
                {background.terms.map((entry, index) => (
                  <div key={index}>
                    <dt>
                      <LinkedText text={entry.term} />
                    </dt>
                    <dd className="inbox-post-text">
                      <LinkedText text={entry.meaning} />
                    </dd>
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
  /** The page is drawn in the open request's main area, not here. */
  isPageApart?: boolean | undefined
}

/** What the request's author wrote to be read by someone who knows nothing of the team: the summary, the background and the parts. It is the body of the first post. */
export function ExplanationView({ model, author, isPageApart = false }: ExplanationViewProps) {
  const alone = wideFlagsOf(model.parts)
  return (
    <div className="inbox-explanation">
      {model.summary === undefined ? null : (
        <p className="inbox-exp-summary">
          <LinkedText text={model.summary} />
        </p>
      )}
      {model.page === undefined || isPageApart ? null : <PageFrame author={author} html={model.page.html} fallback={model.page.fallback} />}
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
