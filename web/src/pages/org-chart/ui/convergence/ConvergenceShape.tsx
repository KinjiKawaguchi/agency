import { Loading, Skeleton } from '@/shared/Skeleton'
import './convergence.css'

/** What the region holds while the nodes are asked: the newest's line and two rows of nodes, as bars. */
export function ConvergenceBars() {
  return (
    <>
      <p className="cv-newest">
        <Skeleton kind="short" />
      </p>
      {[0, 1].map((index) => (
        <div key={index} className="cv-node">
          <Skeleton kind="line" />
        </div>
      ))}
    </>
  )
}

/** The region while its own files come, as high as it is with its title and the bars: the tree of the next org does not move when they are here. */
export function ConvergenceShape() {
  return (
    <div className="cv">
      <p className="cv-title">
        <Skeleton kind="short" />
      </p>
      <Loading quiet>
        <ConvergenceBars />
      </Loading>
    </div>
  )
}
