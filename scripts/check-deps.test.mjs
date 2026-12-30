import assert from "node:assert/strict";
import test from "node:test";
import { checkDeps } from "./check-deps.mjs";

const config = {
  workspace: {
    "anybot-core": [],
    "anybot-store": ["anybot-core"],
    "anybot-files": ["anybot-core", "anybot-store"],
  },
  external: {
    rusqlite: ["anybot-store"],
    reqwest: ["anybot-store"],
  },
};

test("allows permitted workspace and external dependencies and dev-deps", () => {
  const meta = {
    packages: [
      { name: "anybot-core", dependencies: [] },
      {
        name: "anybot-store",
        dependencies: [
          { name: "anybot-core", kind: null },
          { name: "rusqlite", kind: null },
        ],
      },
      {
        name: "anybot-files",
        dependencies: [
          { name: "anybot-core", kind: null },
          { name: "anybot-store", kind: null },
          { name: "rusqlite", kind: "dev" },
        ],
      },
    ],
  };
  assert.deepEqual(checkDeps(meta, config), []);
});

test("rejects disallowed workspace edges and restricted external crates", () => {
  const meta = {
    packages: [
      {
        name: "anybot-core",
        dependencies: [{ name: "anybot-store", kind: null }],
      },
      { name: "anybot-store", dependencies: [] },
      {
        name: "anybot-files",
        dependencies: [{ name: "rusqlite", kind: null }],
      },
    ],
  };
  const errors = checkDeps(meta, config);
  assert.equal(errors.length, 2);
  assert.match(errors[0], /anybot-core -> anybot-store/);
  assert.match(errors[1], /anybot-files -> rusqlite: restricted external crate/);
});
