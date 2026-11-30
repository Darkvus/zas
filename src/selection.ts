/** Index after moving `step` places in a list of `count` items, wrapping around. */
export function moveSelection(current: number, step: 1 | -1, count: number): number {
  return count === 0 ? 0 : (current + step + count) % count;
}
