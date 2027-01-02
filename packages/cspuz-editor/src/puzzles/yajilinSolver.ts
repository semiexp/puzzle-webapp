import type { BoardItem } from "puzzle-board";
import type { SolverAdapter } from "../solver/protocol.ts";
import type { Yajilin } from "./yajilin.ts";

// null denotes an undecided fact, including on edges.
type Grid = (boolean | null)[][];

function isGrid(value: unknown, height: number, width: number): value is Grid {
  return (
    Array.isArray(value) &&
    value.length === height &&
    value.every(
      (row) =>
        Array.isArray(row) &&
        row.length === width &&
        row.every((v) => v === null || typeof v === "boolean"),
    )
  );
}

export const yajilinSolver: SolverAdapter<Yajilin> = {
  id: "yajilin",
  input(state, includeAnswer) {
    const { width, height, clues } = state;
    return includeAnswer ? state : { width, height, clues };
  },
  overlay({ width, height, clues, answer }, facts) {
    if (!facts || typeof facts !== "object") return null;
    const { black, horizontal, vertical } = facts as Record<string, unknown>;
    if (
      !isGrid(black, height, width) ||
      !isGrid(horizontal, height, width - 1) ||
      !isGrid(vertical, height - 1, width)
    )
      return null;

    const data: BoardItem[] = [];
    const color = "#108160";
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = y * width + x;
        if (clues[i]) continue;
        const cx = 2 * x + 1;
        const cy = 2 * y + 1;
        const right = horizontal[y][x];
        const down = vertical[y]?.[x];
        const line =
          right || down || horizontal[y][x - 1] || vertical[y - 1]?.[x];
        if (!answer[i].mark && black[y][x] !== null && !line) {
          data.push({
            x: cx,
            y: cy,
            item: black[y][x] ? "fill" : "smallFilledCircle",
            color,
          });
        }
        if (right != null && !clues[i + 1] && answer[i].right === undefined) {
          data.push({
            x: cx + 1,
            y: cy,
            item: right ? "line" : "cross",
            color,
          });
        }
        if (down != null && !clues[i + width] && answer[i].down === undefined) {
          data.push({ x: cx, y: cy + 1, item: down ? "line" : "cross", color });
        }
      }
    }
    return data;
  },
};
