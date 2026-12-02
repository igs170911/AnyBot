import { describe, expect, it } from "vitest";
import { fakeApi } from "../fakeApi.testutil";

export type Case = {
  name: string;
  call: () => Promise<unknown>;
  route: string;
  /** the body the server must see; undefined means none */
  body?: unknown;
  search?: string;
  reply?: unknown;
  result?: unknown;
};

/** One test per case: the call sends the route's request and returns the reply. */
export function runCases(title: string, cases: Case[]) {
  describe(title, () => {
    it.each(cases)("$name", async (c) => {
      const fake = fakeApi();
      fake.on(c.route, () => c.reply ?? { ok: true });
      const got = await c.call();
      const calls = fake.called(c.route);
      expect(calls).toHaveLength(1);
      expect(fake.calls).toHaveLength(1);
      expect(calls[0].body).toEqual(c.body);
      if (c.search !== undefined) expect(calls[0].url.search).toBe(c.search);
      if (c.result !== undefined) expect(got).toEqual(c.result);
      else expect(got).toEqual(c.reply ?? { ok: true });
    });
  });
}
