import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import { NoticeList, NoticeThings, type NoticeThing } from '@/shared/ui/notice-list'
import '@/i18n/areas/nodesBehind'
import type { NodeBehind } from '../model/useNodesBehind'

/** What is said of the nodes that are behind: the line for them all, and each with what it holds. */
export function useNodesSaid(nodes: readonly NodeBehind[]): { title: string; things: readonly NoticeThing[] } {
  const { t, fmt } = useI18n()
  const words = t.nodesBehind
  const timeOf = ({ since }: NodeBehind) => (since !== undefined && fmt.isTime(since) ? fmt.dateTime(since) : undefined)
  const things = nodes.map((node) => {
    const time = timeOf(node)
    return { key: node.key, name: node.name, at: time === undefined ? undefined : words.since(time), why: words.why(node.held, node.newest) }
  })
  const [first] = nodes
  if (first === undefined || nodes.length > 1) return { title: words.many(nodes.length), things }
  const time = timeOf(first)
  return { title: time === undefined ? words.oneNoTime(first.name) : words.one(first.name, time), things }
}

/** The line of the nodes that are behind: one is named in it, and more stand in the list behind it. What follows from it stands there too. */
export function NodesLine({ nodes }: { nodes: readonly NodeBehind[] }) {
  const words = useI18n().t.nodesBehind
  const { title, things } = useNodesSaid(nodes)
  const [only] = things
  if (things.length === 1 && only !== undefined) return <Info said={title} label={words.about} isTrouble>{only.why} {words.untilOne}</Info>
  return <NoticeList said={title} label={words.about} foot={words.until}><NoticeThings things={things} /></NoticeList>
}
