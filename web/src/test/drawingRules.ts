// What a drawing of the icon set may be made of (design/icons/icons.svg): shapes and their paint, and nothing that runs, loads, links or says a word of its own. The same rules hold the file as
// the XML parser reads it and the sprite as the page's HTML parser makes it, which names and cases things differently.
export const DRAWING_ELEMENTS: ReadonlySet<string> = new Set(['svg', 'symbol', 'title', 'desc', 'path', 'circle', 'rect', 'line', 'polyline', 'polygon', 'ellipse', 'g'])

export const DRAWING_ATTRIBUTES: ReadonlySet<string> = new Set(
  ['id', 'viewBox', 'fill', 'stroke', 'stroke-width', 'stroke-linecap', 'stroke-linejoin', 'stroke-dasharray', 'fill-opacity', 'opacity', 'd', 'cx', 'cy', 'r', 'rx', 'ry', 'x', 'y', 'width', 'height', 'x1', 'y1', 'x2', 'y2', 'points', 'transform', 'xmlns'].map((name) => name.toLowerCase()),
)

/** What in an element tree is not allowed: the elements and the attributes it has beyond the rules, as readable strings. */
export function outsideTheRules(root: Element): string[] {
  const found: string[] = []
  for (const element of Array.from(root.querySelectorAll('*'))) {
    if (!DRAWING_ELEMENTS.has(element.localName.toLowerCase())) found.push(`<${element.localName}>`)
    for (const attribute of Array.from(element.attributes)) if (!DRAWING_ATTRIBUTES.has(attribute.name.toLowerCase())) found.push(`<${element.localName} ${attribute.name}>`)
  }
  return found
}
