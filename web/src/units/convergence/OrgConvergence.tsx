import { useSuspenseQuery } from '@tanstack/react-query'
import { useApi } from '../../api/context'
import { convergenceQuery } from '../../api/lazyQueries/convergence'
import { useI18n } from '../../i18n'
import { Region } from '../../shared/Region'
import { Loading, Skeleton } from '../../shared/Skeleton'
import { NodeRow } from './NodeRow'
import './convergence.css'
import '../../i18n/areas/convergence'

/** The shape of the region while the nodes are asked: the newest's line and two rows of nodes, as bars. */
function ConvergenceSkeleton() {
  const { t } = useI18n()
  return (
    <Loading>
      <p className="cv-newest">
        <Skeleton kind="short" />
      </p>
      {[0, 1].map((index) => (
        <div key={index} className="cv-node">
          <Skeleton kind="line" />
        </div>
      ))}
      <span className="sr-only">{t.convergence.loading}</span>
    </Loading>
  )
}

/** What the node says of the org's nodes: the newest version and since when it is held, then each node, the home node first, in the node's order. */
function ConvergenceOf({ org }: { org: string }) {
  const { t, fmt } = useI18n()
  const api = useApi()
  const { data } = useSuspenseQuery(convergenceQuery(api, org))
  const words = t.convergence
  const { version, since } = data.newest
  return (
    <>
      <p className="cv-newest muted">{since === undefined ? words.newest(version) : words.newestSince(version, fmt.relative(since, t.time.justNow))}</p>
      <ul className="cv-nodes">
        {data.nodes.map((entry) => (
          <NodeRow key={entry.node.origin} entry={entry} newest={version} />
        ))}
      </ul>
    </>
  )
}

/** Under an org's tree: which version of the org's definition each of its nodes holds against the newest, read on its own and again while the screen is open (agency#4221). */
export function OrgConvergence({ org }: { org: string }) {
  const { t } = useI18n()
  return (
    <section className="cv" aria-label={t.convergence.title}>
      <h3 className="cv-title">{t.convergence.title}</h3>
      <Region what={t.convergence.what} skeleton={<ConvergenceSkeleton />}>
        <ConvergenceOf org={org} />
      </Region>
    </section>
  )
}
