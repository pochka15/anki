import { inRange, range } from "lodash";

export type UiWindow = {
  cursor: number;
  size: number;
};

export const Fancy = (w: UiWindow) => ({
  luaCursor: w.cursor + 1,
  range: () => range(w.cursor, w.cursor + w.size),
  inBounds: (i: number): boolean => inRange(i, w.cursor, w.cursor + w.size),
  growDown: (max: number): UiWindow => ({
    ...w,
    size: Math.min(w.size + 1, max - w.cursor),
  }),
  growUp: (): UiWindow => {
    const newCursor = Math.max(0, w.cursor - 1);
    return { cursor: newCursor, size: w.size + (w.cursor - newCursor) };
  },
  shrink: (max: number): UiWindow => {
    if (max <= 0) return { cursor: 0, size: 1 };
    const cursor = Math.min(Math.max(0, w.cursor), max - 1);
    return {
      cursor,
      size: Math.min(Math.max(1, w.size), max - cursor),
    };
  },
  slice: <T>(arr: T[]): T[] => arr.slice(w.cursor, w.cursor + w.size),
  ...w,
});

const withinBounds = (n: number, lo: number, hi: number) =>
  Math.max(lo, Math.min(hi, n));

export const moveWindow = (
  w: UiWindow,
  up: boolean,
  elementsSize: number
): UiWindow => ({
  cursor: withinBounds(
    w.cursor + (up ? -1 : 1),
    0,
    Math.max(0, elementsSize - 1)
  ),
  size: 1,
});

export const moveWindowN = (
  w: UiWindow,
  up: boolean,
  n: number,
  elementsSize: number
): UiWindow => ({
  cursor: withinBounds(
    w.cursor + (up ? -n : n),
    0,
    Math.max(0, elementsSize - 1)
  ),
  size: w.size,
});
