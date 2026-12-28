import { useSyncExternalStore } from 'react'
import frame from '../../../design/icons/icons.svg?frame'
import { onPageDrawings, pageDrawings } from './pageIcons'
import './icons.css'

/**
 * The symbols of every icon, once, at the top of the app, where `Icon` and `StateMark` find them by id: those of the frame from the start, and those of the pages once their file is here. The markup is the
 * repository's own file (`design/icons/icons.svg`), read at build time and never anything from a node or a person; `icons.test.ts` holds that file to the elements and attributes a drawing may have: no
 * script, no style, no address, no foreign content.
 */
export function IconSprite() {
  const pages = useSyncExternalStore(onPageDrawings, pageDrawings)
  return <svg className="icon-sprite" aria-hidden="true" focusable="false" dangerouslySetInnerHTML={{ __html: frame + pages }} />
}
