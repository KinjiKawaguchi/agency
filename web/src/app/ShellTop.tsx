import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import { isNativeApp } from '../nodes/homeNodes'
import { useHomeNodes } from '../nodes/useHomeNodes'

/**
 * The strip at the top of the pane: the name of the home node once the owner lists another one. The viewer's face is not here: wide, it is at the foot of the rail, and on a
 * phone it is the first row of the settings. No entry has a menu of its own here.
 */
export function ShellTop() {
  const { t } = useI18n()
  const { nodes, listed } = useHomeNodes()
  // Once the owner lists another home node, every tab says which one it is, so the work node cannot be taken for the personal one.
  const nodeName = listed.length === 0 || isNativeApp() ? undefined : (nodes.self ?? window.location.host)
  if (nodeName === undefined) return null
  return (
    <div className="shell-top">
      <div className="shell-top-row">
        <Link className="node-chip" to="/settings" search={{ item: 'node' }} title={t.devices.homeNodeTitle}>{nodeName}</Link>
      </div>
    </div>
  )
}
