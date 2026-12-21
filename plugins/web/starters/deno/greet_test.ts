import { assertEquals } from "@std/assert";
import { greet } from "./greet.ts";

Deno.test("greets by name", () => {
  assertEquals(greet("Ada"), "Hello, Ada!");
});
