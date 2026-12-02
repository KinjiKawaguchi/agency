import { useMemo } from 'react'
import { builtSprite, spriteOf } from './registry'
import './icons.css'

/**
 * The symbols of every icon, once, at the top of the app, where `Icon` and `StateMark` find them by id. The markup is the repository's own file (`design/icons/icons.svg`), read at build
 * time and never anything from a node or a person; `icons.test.ts` holds that file to the elements and attributes a drawing may have: no script, no style, no address, no foreign content.
 */
export function IconSprite({ file }: { file?: string }) {
  const markup = useMemo(() => (file === undefined ? builtSprite : spriteOf(file)), [file])
  return <svg className="icon-sprite" aria-hidden="true" focusable="false" dangerouslySetInnerHTML={{ __html: markup }} />
}
