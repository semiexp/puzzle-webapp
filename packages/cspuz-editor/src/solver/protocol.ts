import type { BoardItem } from "puzzle-board";

// Operation and puzzle are independent selectors. Only the puzzle adapter
// needs to understand the shape of its input and the returned facts.
export type SolveRequest = {
  version: 1;
  operation: "solve";
  puzzle: string;
  input: unknown;
};

export type SolverError = { status: "error"; message: string };

export type SolveResult =
  | { status: "solved"; unique: boolean; facts: unknown }
  | { status: "unsatisfiable" }
  | SolverError;

export type SolverAdapter<S> = {
  id: string;
  input: (state: S, includeAnswer: boolean) => unknown;
  overlay: (state: S, facts: unknown) => BoardItem[] | null;
};

export function solveRequest<S>(
  adapter: SolverAdapter<S>,
  state: S,
  includeAnswer: boolean,
): SolveRequest {
  return {
    version: 1,
    operation: "solve",
    puzzle: adapter.id,
    input: adapter.input(state, includeAnswer),
  };
}
