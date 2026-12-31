import type { CSSProperties } from 'react'
import { Icon } from '@/icons/Icon'
import type { PlaceLineProps } from './PlaceLine'
import './placeLevels.css'

/** The way from the org down to the one the page is of, each a level under the last. */
export function PlaceLevels({ org, way, name, unitLink }: PlaceLineProps) {
  const levels = [org, ...way, name]
  return (
    <ol className="place">
      {levels.map((level, depth) => (
        <li key={depth} style={{ '--at': depth } as CSSProperties} aria-current={depth === levels.length - 1 ? 'true' : undefined}>
          {depth === 0 ? <Icon name="org" /> : null}
          <span>{depth === way.length && unitLink !== undefined ? unitLink : level}</span>
        </li>
      ))}
    </ol>
  )
}
