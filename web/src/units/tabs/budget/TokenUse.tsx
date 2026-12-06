import { useState } from 'react'
import { useApi } from '../../../api/context'
import { meQuery } from '../../../api/queries'
import { completeOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { TokenSection } from '../../../usage/TokenUsage'
import '../../../theme/flat.css'

/** The period the sections of one tab share, as the costs page shared it. */
const FIRST_PERIOD = 14

/**
 * The token use of each team of the unit and of the units beneath it that this viewer's node reads, one section for each. A team the node does not give this viewer is not in the list, and
 * the sections keep to themselves: no sum and no count of the unit stands over them.
 */
export default function TokenUse({ org, teams }: { org: string; teams: ReadonlyArray<{ id: string; label: string }> }) {
  const [days, setDays] = useState<number>(FIRST_PERIOD)
  // A team is listed once the node has said which are the viewer's: none is drawn before, and none when it could not say.
  const me = completeOf(useRead(meQuery(useApi())))
  const readable = new Set(me?.orgs.find((one) => one.id === org)?.teams.map((one) => one.id))
  return (
    <>
      {teams.filter((one) => readable.has(one.id)).map((one) => (
        <TokenSection key={one.id} org={org} team={one.id} label={one.label} days={days} onDaysChange={setDays} heading="h3" className="budget-section" />
      ))}
    </>
  )
}
