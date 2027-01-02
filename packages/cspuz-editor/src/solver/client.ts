import type { SolverError } from "./protocol.ts";

// Each request owns its worker. Terminating it also interrupts a running WASM call.
export function startRequest<T>(
  request: string,
  receive: (response: T | SolverError) => void,
) {
  let worker: Worker | undefined;
  let active = true;
  function cancel() {
    active = false;
    worker?.terminate();
  }
  function finish(response: T | SolverError) {
    if (!active) return;
    cancel();
    receive(response);
  }

  try {
    worker = new Worker(new URL("./worker.ts", import.meta.url), {
      type: "module",
    });
    worker.onmessage = (event: MessageEvent<T>) => finish(event.data);
    worker.onerror = (event) =>
      finish({ status: "error", message: event.message });
    worker.onmessageerror = () =>
      finish({ status: "error", message: "Invalid worker message" });
    worker.postMessage(request);
  } catch (error) {
    finish({ status: "error", message: String(error) });
  }
  return cancel;
}
