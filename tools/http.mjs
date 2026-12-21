// http.mjs: reads one request as JSON, sends it, writes the answer as JSON.
import { readFileSync } from "node:fs";

const LIMIT = 2 * 1024 * 1024;
const { method, url, headers, body } = JSON.parse(readFileSync(0, "utf8"));
const start = performance.now();
try {
  const bare = method === "GET" || method === "HEAD";
  const r = await fetch(url, {
    method,
    headers,
    body: bare || body === "" ? undefined : body,
    signal: AbortSignal.timeout(60_000),
  });
  const bytes = new Uint8Array(await r.arrayBuffer());
  const type = r.headers.get("content-type") ?? "";
  const isText = type === "" || /text|json|xml|javascript|urlencoded|graphql|yaml|csv/i.test(type);
  const out = {
    status: r.status,
    text: r.statusText,
    ms: Math.round(performance.now() - start),
    size: bytes.length,
    url: r.url,
    headers: [...r.headers],
    body: isText ? new TextDecoder().decode(bytes.subarray(0, LIMIT)) : "",
    note: isText ? (bytes.length > LIMIT ? "Only the first 2 MB are shown." : "") : `${type}: not text, so it is not shown.`,
  };
  process.stdout.write(JSON.stringify(out));
} catch (e) {
  const why = e.name === "TimeoutError" ? "No answer within a minute" : (e.cause?.message || e.cause?.code || e.message);
  process.stdout.write(JSON.stringify({ error: String(why) }));
}
