import { afterEach, expect, it, vi } from "vite-plus/test";
import { createYoinkClient } from "../../src/lib/yoink-client";

afterEach(() => {
  vi.unstubAllGlobals();
});

it("sends credentials only in the authorization header", async () => {
  const fetcher = vi.fn().mockResolvedValue(Response.json({ id: 4, state: "queued" }));
  vi.stubGlobal("fetch", fetcher);
  expect((await createYoinkClient("secret").resume(4)).id).toBe(4);
  expect(fetcher).toHaveBeenCalledWith(
    "/api/v1/tasks/4/resume",
    expect.objectContaining({
      method: "POST",
      headers: expect.objectContaining({ Authorization: "Bearer secret" }),
    }),
  );
});

it("reads fragmented events and skips keepalives", async () => {
  const stream = new ReadableStream({
    start(controller) {
      for (const part of [
        ': ping\n\ndata: {"id":',
        '1,"bytes":4}\n\ndata: {"state":"resync"}\n\n',
      ]) {
        controller.enqueue(new TextEncoder().encode(part));
      }
      controller.close();
    },
  });
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(stream)));
  const result = [];
  for await (const event of createYoinkClient("test").events()) result.push(event);
  expect(result).toEqual([{ id: 1, bytes: 4 }, { state: "resync" }]);
});

it("extracts structured API error messages and fetches plugin details", async () => {
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ error: "invalid quality" }), { status: 400 }),
      ),
  );
  await expect(createYoinkClient("secret").add({ url: "https://example.com" })).rejects.toThrow(
    "invalid quality",
  );

  const details = [{ id: "http", kind: "builtin", source: "builtin", domains: [], priority: 0 }];
  vi.stubGlobal("fetch", vi.fn().mockResolvedValueOnce(Response.json(details)));
  expect(await createYoinkClient("secret").pluginDetails()).toEqual(details);
});
