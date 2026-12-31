import vectors from '../../../../../../testdata/vectors.json' with { type: 'json' }
import { foldName } from './names'

it('uses the node’s table when warning about an agent or a seat with a lookalike name', () => {
  const { folds, spaces, lookalikes } = vectors.labelFold
  for (const { text, folded } of folds) expect(foldName(text)).toBe(folded)
  for (const space of spaces) expect(foldName(String.fromCodePoint(parseInt(space.slice(2), 16)))).toBe('')
  for (const pair of lookalikes) expect(foldName(pair.slice(0, 1))).toBe(pair.slice(1))
})
