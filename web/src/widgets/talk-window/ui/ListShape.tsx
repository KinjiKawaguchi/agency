import { Loading, Skeleton } from '@/shared/Skeleton'

const ROWS = [0, 1, 2, 3, 4]

/** The choice of a conversation while its files come: the search, a group's heading and five rows, each where it will be. */
export function ListShape() {
  return (
    <Loading>
      <div className="tw-list-shape">
        <Skeleton kind="box" />
        <div>
          <Skeleton kind="short" />
        </div>
        {ROWS.map((row) => (
          <span key={row} className="tw-list-shape-row">
            <Skeleton kind="box" />
            <Skeleton />
          </span>
        ))}
      </div>
    </Loading>
  )
}
