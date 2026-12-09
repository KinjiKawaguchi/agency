import type { ReactNode } from 'react'
import './legend.css'

/** The key of a chart: a row of items, each a colour swatch (`<i>`) and its word. It brings its own style, so that a page that draws it is the same however it is reached. */
export function ChartLegend({ children, className }: { children: ReactNode; className?: string }) {
  return <ul className={className === undefined ? 'legend' : `legend ${className}`}>{children}</ul>
}
