import '@/i18n/areas/requestText'
import { useI18n } from '@/i18n'
import { LinkedText } from '@/links/LinkedText'
import { MockFrame } from './MockFrame'
import type { BarModel, DeltaRowModel, PartModel } from '../model/model'

// The parts of an explanation, drawn as the author's own text inside the body of the request: plain text and plain lists, never a control, and never in the app's own alert or
// confirmation styles (protocol.md, "What a client draws"). The web addresses in the free texts (a part's title and text, a table's headings and cells, a checklist item, a
// caution, a source) are links through `LinkedText` and nothing else ("Links"); the labels of a change and of bars, and a mock, have none. `author` is who wrote them, so
// that a caution is told as theirs.

const Title = ({ title }: { title: string | undefined }) =>
  title === undefined ? null : (
    <p className="inbox-exp-title">
      <LinkedText text={title} />
    </p>
  )

function DeltaRow({ row }: { row: DeltaRowModel }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  return (
    <>
      <dt>{row.label}</dt>
      <dd className={row.effect === undefined ? undefined : `is-${row.effect}`}>
        <span>{row.before}</span>
        <span aria-hidden="true"> → </span>
        <span className="sr-only"> {text.deltaTo} </span>
        <b>{row.after}</b>
        {row.effect === undefined ? null : <span className="sr-only"> {row.effect === 'better' ? text.effectBetter : text.effectWorse}</span>}
      </dd>
    </>
  )
}

function Bar({ bar, unit }: { bar: BarModel; unit: string | undefined }) {
  return (
    <div className="inbox-exp-bar">
      <span>{bar.label}</span>
      <span className="inbox-exp-track" aria-hidden="true">
        <i style={{ width: `${Math.round(bar.fill * 100)}%` }} />
      </span>
      <span className="inbox-exp-num">
        {bar.number}
        {unit ?? '' /* stand-in-ok(optional): no unit is a bare number */}
      </span>
    </div>
  )
}

const toneClass = (tone: 'good' | 'warn' | undefined): string | undefined => (tone === undefined ? undefined : `is-${tone}`)

/** The classes of a body cell: the recommended column's, and the tone the node gave it; none when it has neither. */
const cellClass = (isClaim: boolean, tone: 'good' | 'warn' | undefined): string | undefined => {
  const names = [...(isClaim ? ['is-claim'] : []), ...(tone === undefined ? [] : [`is-${tone}`])]
  return names.length === 0 ? undefined : names.join(' ')
}

function Table({ part }: { part: Extract<PartModel, { kind: 'table' }> }) {
  const { t } = useI18n()
  return (
    <div className="inbox-exp-scroll">
      <table className="inbox-exp-table">
        {part.title === undefined ? null : (
          <caption>
            <LinkedText text={part.title} />
          </caption>
        )}
        <thead>
          <tr>
            {part.columns.map((column, index) => (
              <th key={index} scope="col" className={index === part.recommended ? 'is-claim' : undefined}>
                <LinkedText text={column} />
                {index === part.recommended ? <span className="inbox-exp-claim">{t.requestText.explanation.recommended}</span> : null}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {part.rows.map((row, at) => (
            <tr key={at}>
              {row.map((cell, index) =>
                index === 0 ? (
                  <th key={index} scope="row" className={toneClass(part.tones[at]?.[index])}>
                    <LinkedText text={cell} />
                  </th>
                ) : (
                  <td key={index} className={cellClass(index === part.recommended, part.tones[at]?.[index])} data-label={part.columns[index]}>
                    <LinkedText text={cell} />
                  </td>
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

/** One part of the explanation. */
export function PartView({ part, author, isAlone }: { part: PartModel; author: string; isAlone: boolean }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  switch (part.kind) {
    case 'text':
      return (
        <div className="inbox-exp-part is-wide">
          <Title title={part.title} />
          <p className={part.tone === undefined ? 'inbox-post-text' : `inbox-post-text is-${part.tone}`}>
            <LinkedText text={part.text} />
          </p>
        </div>
      )
    case 'delta':
      return (
        <div className={`inbox-exp-part${isAlone ? ' is-wide' : ''}`}>
          <Title title={part.title} />
          <dl className="inbox-exp-delta">
            {part.rows.map((row, index) => (
              <DeltaRow key={index} row={row} />
            ))}
          </dl>
        </div>
      )
    case 'table':
      return (
        <div className="inbox-exp-part is-wide">
          <Table part={part} />
        </div>
      )
    case 'bars':
      return (
        <div className={`inbox-exp-part${isAlone ? ' is-wide' : ''}`}>
          <Title title={part.title} />
          {part.items.map((bar, index) => (
            <Bar key={index} bar={bar} unit={part.unit} />
          ))}
        </div>
      )
    case 'checklist':
      return (
        <div className={`inbox-exp-part${isAlone ? ' is-wide' : ''}`}>
          <Title title={part.title} />
          <ul className="inbox-exp-checks">
            {part.items.map((item, index) => (
              <li key={index} className={item.isDone ? 'is-done' : undefined}>
                <span className="inbox-exp-mark" aria-hidden="true">
                  {item.isDone ? '✓' : ''}
                </span>
                <span>
                  <LinkedText text={item.text} /> <span className="inbox-exp-state">{item.isDone ? text.done : text.todo}</span>
                </span>
              </li>
            ))}
          </ul>
        </div>
      )
    case 'mock':
      return <MockFrame title={part.title} author={author} html={part.html} fallback={part.fallback} />
    case 'caution':
      return (
        <div className="inbox-exp-part is-wide inbox-exp-caution">
          <p className="inbox-exp-title">{text.caution(author)}</p>
          <p className="inbox-post-text">
            <LinkedText text={part.text} />
          </p>
        </div>
      )
    case 'source':
      return (
        <p className="inbox-exp-part is-wide inbox-exp-source">
          <span>{text.source}</span> <LinkedText text={part.text} />
        </p>
      )
  }
}
