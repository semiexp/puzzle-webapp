import createEngine from "./engine.js";
import type { Engine } from "./engine.js";

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let instance: Promise<Engine> | undefined;

self.onmessage = async ({ data }: MessageEvent<string>) => {
  try {
    const engine = await (instance ??= createEngine());
    const input = encoder.encode(data);
    const start = engine._reserve_input(input.length);
    engine.HEAPU8.set(input, start);
    const result = engine._process_request();
    const bytes = engine.HEAPU8.subarray(
      result,
      result + engine._response_len(),
    );
    self.postMessage(JSON.parse(decoder.decode(bytes)));
  } catch (error) {
    instance = undefined;
    self.postMessage({ status: "error", message: String(error) });
  }
};
