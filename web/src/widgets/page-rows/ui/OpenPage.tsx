import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { PageRow, RowContext } from '../model/row'
import './pageRows.css'

const TITLE = 'open-page-title'

interface OpenPageProps<Context extends RowContext> {
  row: PageRow<Context>
  context: Context
  /** What stands over the heading: the way back to the list, where the page is a screen of its own. */
  back?: ReactNode
  /** What stands in the heading instead of the page's icon and name. */
  heading?: ReactNode
}

/** The page that is open: its heading, the one line it says of itself, and what it holds. */
export function OpenPage<Context extends RowContext>({ row, context, back, heading }: OpenPageProps<Context>): ReactNode {
  const { t } = useI18n()
  return (
    <article className="open-page" aria-labelledby={TITLE}>
      {back}
      <header>
        <h2 id={TITLE}>
          {heading ?? (
            <>
              <Icon name={row.icon} />
              {row.title(t)}
            </>
          )}
        </h2>
        {row.about === undefined ? null : <p className="muted">{row.about(t)}</p>}
      </header>
      <row.Detail context={context} />
    </article>
  )
}
