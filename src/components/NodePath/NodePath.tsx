import { Fragment } from "react";

const PATH_SEPARATOR = " › ";

interface Props {
  /** The ancestors' titles, outermost first. */
  titles: readonly string[];
  className: string | undefined;
}

/**
 * The path to a node, as a card draws it under its title. Left to right with each title isolated:
 * `›` is mirrored between two right-to-left titles otherwise. Nothing for a node with no ancestors.
 */
export default function NodePath({ titles, className }: Props) {
  if (titles.length === 0) return null;
  return (
    <span className={className} dir="ltr">
      {titles.map((title, index) => (
        <Fragment key={`${index}-${title}`}>
          {index > 0 && PATH_SEPARATOR}
          <bdi>{title}</bdi>
        </Fragment>
      ))}
    </span>
  );
}
