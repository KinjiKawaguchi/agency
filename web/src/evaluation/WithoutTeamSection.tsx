import type { MergedCounts, OrgWithoutTeam } from '../api/evaluationApi'
import { useI18n } from '../i18n'
import { PULL_REQUEST_TYPES, totalMerged } from '../trends/series'
import '../i18n/areas/evaluation'

/** The types a count has, in the screen's order, with how many of each: `New feature 1 · Fix 2`. */
export function typesOf(counts: MergedCounts, names: Record<string, string>): string {
  return PULL_REQUEST_TYPES.filter((type) => counts[type] > 0)
    .map((type) => `${names[type]} ${counts[type]}`)
    .join(' · ')
}

/**
 * The org's pull requests without a team (docs/glossary.md): merged in a repository that teams share, with no option in the board's team field on
 * the issue they close, or closing none. The node counts each once, for the first team that lists the repository; the screen draws what it says,
 * by repository, then the total, so that the teams' numbers and these are every pull request merged.
 */
export function WithoutTeamSection({ withoutTeam }: { withoutTeam: OrgWithoutTeam }) {
  const { t, fmt } = useI18n()
  const text = t.evaluation.withoutTeam
  return (
    <section className="ev-team" aria-label={text.title}>
      <h2 className="sub-head">{text.title}</h2>
      <p className="muted">{text.lead}</p>
      <div className="ev-table-wrap pane-scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">{text.repository}</th>
              <th scope="col">{text.merged}</th>
              <th scope="col">{text.byType}</th>
              <th scope="col">{text.reverts}</th>
            </tr>
          </thead>
          <tbody>
            {withoutTeam.byRepository.map((repository) => (
              <tr key={repository.repo}>
                <th scope="row">{repository.repo}</th>
                <td>{fmt.integer(totalMerged(repository.merged))}</td>
                <td>{typesOf(repository.merged, t.evaluation.types)}</td>
                <td>{fmt.integer(repository.reverts)}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">{text.total}</th>
              <td>{fmt.integer(totalMerged(withoutTeam.merged))}</td>
              <td>{typesOf(withoutTeam.merged, t.evaluation.types)}</td>
              <td>{fmt.integer(withoutTeam.reverts)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    </section>
  )
}
