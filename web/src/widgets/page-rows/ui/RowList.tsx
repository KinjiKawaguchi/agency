import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import type { PageRow, RowContext } from '../model/row'
import { RowMark, type RowMarkOf } from './RowMark'
import './pageRows.css'
import '@/i18n/areas/settingsScreen'
import '@/shared/ui/theme.css'

interface RowListProps<Context extends RowContext> {
  rows: ReadonlyArray<PageRow<Context>>
  /** The id of the open page. */
  open: string | undefined
  /** Until it is known who the viewer is, a bar stands where the rows will be. */
  isLoading: boolean
  marks: readonly RowMarkOf[]
  onSelect: (row: string) => void
}

interface Place {
  top: number
  height: number
}

/** Where the open row stands in the list, so that the mark behind it slides to the next one. It is read again whenever the list changes its size. */
function useMark() {
  const list = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<Place>()
  useLayoutEffect(() => {
    const read = () => {
      const row = list.current?.querySelector<HTMLElement>('[aria-current]')
      setPlace((now) => {
        if (row === null || row === undefined) return undefined
        return now?.top === row.offsetTop && now.height === row.offsetHeight ? now : { top: row.offsetTop, height: row.offsetHeight }
      })
    }
    read()
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(read)
    if (list.current !== null) observer?.observe(list.current)
    return () => observer?.disconnect()
  })
  return { list, place }
}

/** The pages of an entry, one row each, with a mark behind the open one. */
export function RowList<Context extends RowContext>({ rows, open, isLoading, marks, onSelect }: RowListProps<Context>): ReactNode {
  const { t } = useI18n()
  const { list, place } = useMark()
  if (isLoading) {
    return (
      <div role="status" aria-busy="true">
        <span className="sr-only">{t.settingsScreen.loading}</span>
        <Skeleton kind="box" />
      </div>
    )
  }
  return (
    <div className="page-rows-list" ref={list}>
      {place === undefined ? null : <span className="page-rows-mark" aria-hidden="true" style={place} />}
      {rows.map((row) => (
        <PlainButton key={row.id} look="row" className="page-row" aria-current={open === row.id ? 'true' : undefined} onClick={() => onSelect(row.id)}>
          <Icon name={row.icon} />
          <span className="page-row-title">{row.title(t)}</span>
          <RowMark row={row.id} marks={marks} />
          <span className="page-row-open" aria-hidden="true">
            ›
          </span>
        </PlainButton>
      ))}
    </div>
  )
}
