import type { ComponentProps } from "react";
import NodeIcon from "./NodeIcon";
import { GLYPH_FILL, glyphHeight } from "./flow-mark";

interface Props extends Omit<ComponentProps<typeof NodeIcon>, "cx" | "cy" | "r" | "opacity"> {
  /** Half the glyph's width, and of the square an ordinary icon takes. */
  halfSize: number;
  className?: string | undefined;
}

/**
 * A node's icon as a picture of its own, for rows and cards. A Flow item's pair is taller than it is
 * wide, and the picture takes that height, so the row grows rather than clipping or crowding it.
 */
export default function NodeGlyph({ halfSize, className, ...icon }: Props) {
  const side = 2 * halfSize;
  const height = glyphHeight(icon.kind, halfSize);
  return (
    <svg width={side} height={height} viewBox={`0 0 ${side} ${height}`} className={className} aria-hidden="true">
      <NodeIcon {...icon} cx={halfSize} cy={height / 2} r={halfSize * GLYPH_FILL} opacity={1} />
    </svg>
  );
}
