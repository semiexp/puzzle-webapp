import type { Board } from "puzzle-board";
import type { ParseKeys } from "i18next";
import type { IconName } from "./Icon.tsx";
import type { SolverAdapter } from "./solver/protocol.ts";

export type Size = { width: number; height: number };
export type Cell = { x: number; y: number };
export type Mode = "problem" | "answer";
export type Direction = "up" | "right" | "down" | "left";

export type Stroke = {
  // Adjacent cells in visit order. A short drag can still set a direction
  // without leaving the starting cell.
  path: Cell[];
  edgeNeighbor?: Cell;
  direction?: Direction;
  rightButton?: boolean;
  erase?: boolean;
};

type Tool<T> = {
  id: T;
  icon: IconName;
  name: ParseKeys;
  click: ParseKeys;
  drag?: ParseKeys;
};

export type Puzzle<S extends Size, T extends string> = {
  name: ParseKeys;
  solver: SolverAdapter<S>;
  instructions: Record<Mode, ParseKeys>;
  tools: Record<Mode, readonly [Tool<T>, ...Tool<T>[]]>;
  create: (size: Size) => S;
  clear: (state: S, mode: Mode) => S;
  board: (state: S, mode: Mode) => Board;
  stroke: (
    state: S,
    mode: Mode,
    tool: T,
    stroke: Stroke,
  ) => { state: S; cursor: Cell };
  input: (state: S, mode: Mode, cursor: Cell, key: string) => S;
};

export const steps = {
  up: { x: 0, y: -1 },
  right: { x: 1, y: 0 },
  down: { x: 0, y: 1 },
  left: { x: -1, y: 0 },
};

export function inside({ width, height }: Size, { x, y }: Cell) {
  return x >= 0 && x < width && y >= 0 && y < height;
}

// Positions are in cell units, so the hit area scales with the board.
export function edgeNeighbor(size: Size, point: Cell): Cell | undefined {
  const x = Math.floor(point.x);
  const y = Math.floor(point.y);
  const dx = point.x - x - 0.5;
  const dy = point.y - y - 0.5;
  if (Math.max(Math.abs(dx), Math.abs(dy)) < 0.3) return;
  const neighbor =
    Math.abs(dx) > Math.abs(dy)
      ? { x: x + Math.sign(dx), y }
      : { x, y: y + Math.sign(dy) };
  if (inside(size, neighbor)) return neighbor;
}

export function isClick(mode: Mode, stroke: Stroke) {
  // A direction within one cell sets a clue arrow, but never starts an answer drag.
  return stroke.path.length === 1 && (mode === "answer" || !stroke.direction);
}

export function applyPointerStroke<S extends Size, T extends string>(
  puzzle: Puzzle<S, T>,
  state: S,
  mode: Mode,
  tool: T,
  cursor: Cell,
  stroke: Stroke,
) {
  const cell = stroke.path[0];
  if (
    mode === "problem" &&
    isClick(mode, stroke) &&
    (cell.x !== cursor.x || cell.y !== cursor.y)
  ) {
    return { state, cursor: cell };
  }
  return puzzle.stroke(state, mode, tool, stroke);
}

// Pointer events can skip cells during a quick sweep. Connect the samples
// with unit horizontal/vertical steps, never a diagonal edge.
export function extendPath(path: Cell[], target: Cell): Cell[] {
  let { x, y } = path[path.length - 1];
  const result = [...path];
  while (x !== target.x || y !== target.y) {
    const dx = target.x - x;
    const dy = target.y - y;
    if (Math.abs(dx) >= Math.abs(dy)) x += Math.sign(dx);
    else y += Math.sign(dy);
    result.push({ x, y });
  }
  return result;
}
