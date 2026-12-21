import { greet } from "./greet.ts";

Deno.serve({ port: 8000 }, (request) => {
  const name = new URL(request.url).searchParams.get("name") ?? "world";
  return Response.json({ message: greet(name) });
});
