// @vitest-environment-options {"url":"http://127.0.0.1:1420/"}
import { beforeEach, describe, expect, it, vi } from "vitest";

const tokenKey = "mix.local-web-token";

beforeEach(() => {
  vi.restoreAllMocks();
  vi.resetModules();
  window.sessionStorage.clear();
  window.history.replaceState({}, "", "/");
});

describe("Local Web token lifecycle", () => {
  it("uses a new fragment token when an existing tab receives a new launch URL", async () => {
    window.sessionStorage.setItem(tokenKey, "stale-token");
    const api = await import("./api");
    window.history.replaceState({}, "", "/#token=fresh-token");
    const fetch = vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response("{}", {
      status: 200,
      headers: { "content-type": "application/json" },
    }));

    await api.request("/api/health");

    const headers = new Headers(fetch.mock.calls[0][1]?.headers);
    expect(headers.get("x-mix-token")).toBe("fresh-token");
    expect(window.sessionStorage.getItem(tokenKey)).toBe("fresh-token");
    expect(window.location.hash).toBe("");
  });

  it("keeps the new connection when an earlier request finishes with a 401", async () => {
    window.history.replaceState({}, "", "/#token=old-token");
    const api = await import("./api");
    let finishOldRequest!: (value: Response) => void;
    const delayed = new Promise<Response>((resolve) => { finishOldRequest = resolve; });
    const fetch = vi.spyOn(globalThis, "fetch")
      .mockReturnValueOnce(delayed)
      .mockResolvedValue(new Response("{}"));

    const first = api.request("/api/health");
    await vi.waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
    window.history.replaceState({}, "", "/#token=new-token");
    await api.request("/api/health");
    finishOldRequest(new Response(JSON.stringify({ code: "MIX_AUTH_REQUIRED" }), { status: 401 }));

    await expect(first).rejects.toMatchObject({ code: "MIX_AUTH_REQUIRED" });
    expect(sessionStorage.getItem(tokenKey)).toBe("new-token");
  });

  it("forgets a token rejected by the local service", async () => {
    window.history.replaceState({}, "", "/#token=expired-token");
    const api = await import("./api");
    vi.spyOn(globalThis, "fetch").mockResolvedValue(new Response(JSON.stringify({
      code: "MIX_AUTH_REQUIRED",
      error: "local service authentication failed",
    }), {
      status: 401,
      headers: { "content-type": "application/json" },
    }));

    await expect(api.request("/api/health")).rejects.toMatchObject({ code: "MIX_AUTH_REQUIRED" });

    expect(window.sessionStorage.getItem(tokenKey)).toBeNull();
  });
});
