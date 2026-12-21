import runSolver from "./solver.js";
import { readTrace } from "./trace";
import type { Trace } from "./trace";

export type SolverResult = { trace: Trace } | { error: string };

async function solve(url: string): Promise<SolverResult> {
  // Only pass URLs to the CLI, never file names or command-line options.
  if (!/^https?:\/\//.test(url))
    return { error: "パズルの URL を入力してください。" };

  let output = "";
  let error = "";
  await runSolver({
    arguments: [url],
    print: (line) => {
      output += line;
    },
    printErr: (line) => {
      error += line;
    },
  });
  if (error) return { error: error.replace(/^solver: /, "") };
  return { trace: readTrace(JSON.parse(output)) };
}

self.onmessage = async ({ data }: MessageEvent<string>) => {
  try {
    self.postMessage(await solve(data));
  } catch (e) {
    console.error(e);
    self.postMessage({
      error: "解析に失敗しました。問題の URL を確認してください。",
    });
  }
};
