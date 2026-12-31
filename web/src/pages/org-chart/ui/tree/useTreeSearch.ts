import { useMemo } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { Narrowed, UnitTree } from '../../model/unitModel'
import { everythingIn, isFoundByName, narrowTree, searchTree } from './unitSearch'

/** What the words of a search leave of an organization's tree; nothing while there are none, and the tree is whole. Among several (`hasName`) an organization's own name finds all of it. */
export function narrowedBy(chart: OrgChart, tree: UnitTree, query: string, hasName: boolean): Narrowed | undefined {
  if (query.trim() === '') return undefined
  return hasName && isFoundByName(chart.label, query) ? everythingIn(chart) : narrowTree(tree, searchTree(chart, tree, query))
}

/** `narrowedBy`, kept while neither the chart nor the words change. */
export const useNarrowed = (chart: OrgChart, tree: UnitTree, query: string, hasName: boolean): Narrowed | undefined =>
  useMemo(() => narrowedBy(chart, tree, query, hasName), [chart, tree, query, hasName])
