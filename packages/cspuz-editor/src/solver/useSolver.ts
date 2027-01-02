import { useEffect, useState } from "react";
import type { BoardItem } from "puzzle-board";
import { createSolverClient } from "./client.ts";
import { solveRequest } from "./protocol.ts";
import type { SolveResult, SolverAdapter } from "./protocol.ts";

type Display =
  | { status: "unique" | "multiple"; items: BoardItem[] }
  | { status: "off" | "working" | "unsatisfiable" | "error"; items?: never };

type Job = {
  mode: "once" | "auto";
  request: string;
  result?: SolveResult;
};

// Compare the actual solver input so ignored answer edits keep the result.
// Once discarded, a one-time solve stays off even if the edit is undone.
export function updateJob(job: Job, request: string): Job | null {
  if (job.request === request) return job;
  return job.mode === "auto" ? { mode: "auto", request } : null;
}

export function useSolver<S>(
  adapter: SolverAdapter<S>,
  state: S,
  includeAnswer: boolean,
) {
  const [client] = useState(createSolverClient);
  const [current, setJob] = useState<Job | null>(null);

  function serialize() {
    return JSON.stringify(solveRequest(adapter, state, includeAnswer));
  }

  const job = current && updateJob(current, serialize());
  if (job !== current) setJob(job);
  const request = job?.request;

  useEffect(() => client.dispose, [client]);

  useEffect(() => {
    if (request === undefined) return;
    return client.startRequest<SolveResult>(request, (result) =>
      setJob((pending) =>
        pending?.request === request ? { ...pending, result } : pending,
      ),
    );
  }, [client, request]);

  return {
    autoSolve: job?.mode === "auto",
    solution: display(adapter, state, job),
    start: (mode: Job["mode"]) =>
      setJob((active) =>
        active ? { ...active, mode } : { mode, request: serialize() },
      ),
    stop: () => setJob(null),
  };
}

function display<S>(
  adapter: SolverAdapter<S>,
  state: S,
  job: Job | null,
): Display {
  if (!job) return { status: "off" };
  const { result } = job;
  if (!result) return { status: "working" };
  if (result.status !== "solved") return { status: result.status };
  const items = adapter.overlay(state, result.facts);
  if (!items) return { status: "error" };
  return { status: result.unique ? "unique" : "multiple", items };
}
