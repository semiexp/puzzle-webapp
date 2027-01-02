import { useEffect, useState } from "react";
import type { BoardItem } from "puzzle-board";
import { startRequest } from "./client.ts";
import { solveRequest } from "./protocol.ts";
import type { SolveResult, SolverAdapter } from "./protocol.ts";

type Display =
  | { status: "unique" | "multiple"; items: BoardItem[] }
  | { status: "off" | "working" | "unsatisfiable" | "error"; items?: never };

export function useAutoSolve<S>(
  adapter: SolverAdapter<S>,
  state: S,
  enabled: boolean,
  includeAnswer: boolean,
): Display {
  // Key by what the solver actually receives. Cursor movement and ignored
  // answer edits must not restart a search.
  const request = enabled
    ? JSON.stringify(solveRequest(adapter, state, includeAnswer))
    : null;
  const [last, setLast] = useState<{ request: string; result: SolveResult }>();

  useEffect(() => {
    if (request === null) return;
    let cancel: (() => void) | undefined;
    const timer = setTimeout(() => {
      cancel = startRequest<SolveResult>(request, (result) =>
        setLast({ request, result }),
      );
    }, 100);
    return () => {
      clearTimeout(timer);
      cancel?.();
    };
  }, [request]);

  if (request === null) return { status: "off" };
  if (last?.request !== request) return { status: "working" };
  const { result } = last;
  if (result.status !== "solved") return { status: result.status };
  const items = adapter.overlay(state, result.facts);
  if (!items) return { status: "error" };
  return { status: result.unique ? "unique" : "multiple", items };
}
