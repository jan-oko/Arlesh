/**
 * The ids around the place `to` that the row at `from` is dropped into: what a move tells the
 * server, which places a row between rows rather than at a number.
 */
export function neighbours(ids: readonly string[], from: number, to: number): { after?: string; before?: string } {
  const rest = ids.filter((_, index) => index !== from);
  const after = rest[to - 1];
  const before = rest[to];
  return { ...(after === undefined ? {} : { after }), ...(before === undefined ? {} : { before }) };
}
