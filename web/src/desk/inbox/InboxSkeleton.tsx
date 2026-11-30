import { useI18n } from '../../i18n'
import { Summary } from './Summary'

const Bar = ({ width, height = 14 }: { width: string; height?: number }) => <span className="skeleton" style={{ width, height }} aria-hidden="true" />

function CardShape({ lines, sub }: { lines: readonly string[]; sub: string }) {
  return (
    <div className="inbox-card inbox-card-shape">
      <span className="inbox-card-top">
        <Bar width="84px" height={20} />
        <Bar width="38px" />
      </span>
      {lines.map((width) => (
        <Bar key={width} width={width} height={16} />
      ))}
      <Bar width={sub} />
    </div>
  )
}

/**
 * What stands where the inbox will be while the teams are read: the words the page knows stay, and each value the node has not given is a bar. The shape
 * is the real one (a heading and the sentence, the search, the kinds, the groups of cards), and no count is drawn that was not given.
 */
export function InboxSkeleton() {
  const { t } = useI18n()
  const text = t.desk.inbox
  return (
    <div role="status" aria-busy="true">
      <span className="sr-only">{text.loading}</span>
      <div className="inbox">
        <header className="inbox-head">
          <h1>{text.title}</h1>
          <Summary requests={null} waiting={null} />
        </header>
        <div className="inbox-search">
          <input type="search" disabled placeholder={text.search} aria-label={text.search} />
          <button type="button" className="btn" disabled>
            {text.filter}
          </button>
        </div>
        <div className="inbox-kinds" role="group" aria-label={text.kindsLabel}>
          {(['all', 'decision', 'question', 'sign'] as const).map((kind) => (
            <button type="button" key={kind} disabled aria-pressed={kind === 'all'}>
              {text.kinds[kind]}
            </button>
          ))}
        </div>
        <Bar width="30%" />
        <CardShape lines={['88%', '52%']} sub="58%" />
        <CardShape lines={['70%']} sub="46%" />
        <Bar width="22%" />
        <CardShape lines={['94%', '66%']} sub="52%" />
      </div>
    </div>
  )
}
