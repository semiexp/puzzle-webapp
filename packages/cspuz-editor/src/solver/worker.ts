import createEngine from "./engine.js";

// One operation per worker so even a synchronous search can be cancelled.
self.onmessage = async ({ data }: MessageEvent<string>) => {
  try {
    const engine = await createEngine();
    const input = new TextEncoder().encode(data);
    const start = engine._reserve_input(input.length);
    engine.HEAPU8.set(input, start);
    const result = engine._process_request();
    const bytes = engine.HEAPU8.subarray(
      result,
      result + engine._response_len(),
    );
    self.postMessage(JSON.parse(new TextDecoder().decode(bytes)));
  } catch (error) {
    self.postMessage({ status: "error", message: String(error) });
  }
};
