import type { ChartMember, OrgChart } from '@/api/clientApi'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { placeRowsOf } from '../model/placeRows'

// The card's parts that a page draws by itself. They are given late: what only names someone, as the talk window does, takes none of the card with it.

/** The height of a row of the branch (card/place.css, which comes with the branch itself). */
const PLACE_ROW = { display: 'grid', alignContent: 'center', height: 26 } as const

/** A bar in a row of its height for each row the branch will have, which the chart already tells, so that what stands under it does not move. */
const PlaceWaits = ({ chart, member }: { chart: OrgChart; member: ChartMember }) => (
  <Loading quiet>
    {placeRowsOf(chart, member, false).map(({ key }) => (
      <div key={key} style={PLACE_ROW}>
        <Skeleton kind="line" />
      </div>
    ))}
  </Loading>
)

export const Place = lazyPage(() => import('./card/Place').then((module) => ({ default: module.Place })), PlaceWaits)

/** Nothing stands in for it: whether anything waits is told with it. */
export const Asks = lazyPage(() => import('./Asks').then((module) => ({ default: module.Asks })), () => null)
