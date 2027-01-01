import type { Explanation } from '@/api/teamview'
import type { Panel } from '@/api/calls/unitPlugins'
import { ExplanationView, modelOf } from '@/entities/explanation'
import { WithoutLinks } from '@/shared/ui/links'
import { partsOf } from './panelRules'

const drawnOf = (panel: Panel) => modelOf({ parts: partsOf(panel) } as unknown as Explanation)

/** Whether anything of what the plugin gave can be drawn: a table with no row, or a part of a kind this page does not know, draws nothing. */
export const isDrawn = (panel: Panel): boolean => drawnOf(panel) !== undefined

/** What a plugin shows itself, drawn as the parts of an explanation are, with no link in it. */
export function PluginParts({ panel }: { panel: Panel }) {
  const model = drawnOf(panel)
  if (model === undefined) return null
  return (
    <WithoutLinks>
      <ExplanationView model={model} author={panel.label} />
    </WithoutLinks>
  )
}
