import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import { isNativeApp } from '../nodes/homeNodes'
import { useHomeNodes } from '../nodes/useHomeNodes'
import { useMainMenu } from './useMainMenu'

/**
 * The strip at the top of the pane: the name of the home node once the owner lists another one, and the menu of the page's entry when it has pages of its own. The viewer's face is
 * not here: wide, it is at the foot of the rail, and on a phone it is the first row of the settings.
 */
export function ShellTop() {
  const { t } = useI18n()
  const { nodes, listed } = useHomeNodes()
  const { current, pagesOf } = useMainMenu()
  // Once the owner lists another home node, every tab says which one it is, so the work node cannot be taken for the personal one.
  const nodeName = listed.length === 0 || isNativeApp() ? undefined : (nodes.self ?? window.location.host)
  const pages = current === undefined ? [] : pagesOf(current)
  const hasSection = current !== undefined && pages.length >= 2
  if (nodeName === undefined && !hasSection) return null
  return (
    <div className="shell-top">
      <div className="shell-top-row">
        {nodeName === undefined ? null : <Link className="node-chip" to="/settings" search={{ item: 'node' }} title={t.devices.homeNodeTitle}>{nodeName}</Link>}
      </div>
      {hasSection ? (
        <nav className="subnav" aria-label={t.nav.section(current.label(t))}>
          {pages.map((page) => (
            <Link key={page.to /* shown-ok(route): a path */} to={page.to}>
              {page.label(t)}
            </Link>
          ))}
        </nav>
      ) : null}
    </div>
  )
}
