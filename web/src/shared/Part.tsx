import type { ReactElement, ReactNode } from 'react'
import { Icon } from '../icons/Icon'
import type { IconName } from '../icons/names'
import { PartAbout } from './PartAbout'
import './ui/theme.css'
import './part.css'

interface PartHeadProps {
  title: string
  /** By its name in the set, or a drawing of its own where the set has none. */
  icon: IconName | ReactElement
  /** What the part means, which an ⓘ after the title tells. */
  about?: ReactNode
  /** What stands right after the title: how many there are. */
  beside?: ReactNode
  /** What is done with the part, or how it stands, at the end of the line. */
  end?: ReactNode
}

/** The heading of a part of a page: its icon, its title, and what can be done with it at the end of the line. */
export function PartHead({ title, icon, about, beside, end }: PartHeadProps) {
  return (
    <div className="part-head">
      {typeof icon === 'string' ? <Icon name={icon} /> : icon}
      <h3>{title}</h3>
      {about === undefined ? null : <PartAbout title={title}>{about}</PartAbout>}
      {beside}
      {end === undefined || end === null ? null : <span className="part-end">{end}</span>}
    </div>
  )
}

interface PartProps extends PartHeadProps {
  className?: string
  children: ReactNode
}

/** One part of a page of the organization, a region named by its title. Parts stand apart by space, with no box and no line. */
export function Part({ title, icon, about, beside, end, className, children }: PartProps) {
  return (
    <section className={className === undefined ? 'part' : `part ${className}`} aria-label={title}>
      <PartHead title={title} icon={icon} about={about} beside={beside} end={end} />
      {children}
    </section>
  )
}

/** A part with nothing in it, or that cannot say what is in it: the icon of the part, and the sentence that says which. */
export function Nothing({ icon, children }: { icon: IconName; children: ReactNode }) {
  return (
    <div className="part-nothing">
      <Icon name={icon} />
      <p>{children}</p>
    </div>
  )
}
