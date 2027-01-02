import type { SolverError } from "./protocol.ts";

export function createSolverClient() {
  let worker: Worker | undefined;
  let cancelPending: (() => void) | undefined;

  function dispose() {
    cancelPending = undefined;
    worker?.terminate();
    worker = undefined;
  }

  function startRequest<T>(
    request: string,
    receive: (response: T | SolverError) => void,
  ) {
    // Only terminating the worker can interrupt a synchronous WASM call.
    cancelPending?.();
    function cancel() {
      if (cancelPending === cancel) dispose();
    }
    cancelPending = cancel;

    function fail(message: string) {
      if (cancelPending !== cancel) return;
      dispose();
      receive({ status: "error", message });
    }

    try {
      worker ??= new Worker(new URL("./worker.ts", import.meta.url), {
        type: "module",
      });
      worker.onmessage = (event: MessageEvent<T>) => {
        if (cancelPending !== cancel) return;
        // React also runs the previous cleanup after a completed request.
        cancelPending = undefined;
        receive(event.data);
      };
      worker.onerror = (event) => fail(event.message);
      worker.onmessageerror = () => fail("Invalid worker message");
      worker.postMessage(request);
    } catch (error) {
      fail(String(error));
    }
    return cancel;
  }

  return { startRequest, dispose };
}
