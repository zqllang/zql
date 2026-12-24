import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import { loadZql } from "../dist/node.js";

const zql = await loadZql();
const fixture = (name) =>
  readFile(new URL(`../../../crates/zql-proof/tests/fixtures/${name}.json`, import.meta.url), "utf8");
const proof = await fixture("testnet-4300000");
const minValueProof = await fixture("testnet-4300000-min-value");
const edited = (edit) => {
  const artifact = JSON.parse(proof);
  edit(artifact);
  return JSON.stringify(artifact);
};

test("compiles the supported query", () => {
  const result = zql.compile("prove exists note from zcash.orchard where note.unspent = true;");
  assert.equal(result.ok, true);
  assert.equal(result.plan, "orchard-unspent-note-exists");
});

test("compiles a minimum value", () => {
  const result = zql.compile(
    "PROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true AND note.value > 9_999_999;",
  );
  assert.equal(result.plan, "orchard-unspent-note-with-min-value");
  assert.match(result.canonical, /AND note\.value >= 10000000;$/);
});

test("locates diagnostics", () => {
  const result = zql.compile("PROVE EXISTS note\nFROM zcash.sapling\nWHERE note.unspent = true;");
  assert.equal(result.ok, false);
  assert.equal(result.diagnostics[0].code, "ZQL502");
  assert.deepEqual(result.diagnostics[0].start, { line: 2, column: 6 });
});

test("verifies a real proof", () => {
  const result = zql.verify(proof, { challenge: "zql end-to-end test" });
  assert.equal(result.status, "valid");
  assert.equal(result.claim.snapshot.height, 4_300_000);
  assert.equal(result.claim.min_value, null);
});

test("verifies a real minimum value and rejects a larger one", () => {
  const result = zql.verify(minValueProof, { challenge: "zql minimum value test" });
  assert.equal(result.status, "valid");
  assert.equal(result.claim.min_value, 10_000_000);
  const larger = minValueProof.replace(">= 10000000;", ">= 100000000;");
  assert.equal(zql.verify(larger).status, "invalid");
});

test("rejects altered proofs", () => {
  const flip = (hex) => (hex[0] === "0" ? "1" : "0") + hex.slice(1);
  const edits = [
    (a) => (a.proof.zkproof = flip(a.proof.zkproof)),
    (a) => (a.proof.nullifier = flip(a.proof.nullifier)),
    (a) => (a.proof.spend_auth_sig = flip(a.proof.spend_auth_sig)),
    (a) => (a.challenge = "something else"),
    (a) => (a.query = "PROVE COUNT note FROM zcash.orchard;"),
  ];
  for (const edit of edits) {
    assert.equal(zql.verify(edited(edit)).status, "invalid", String(edit));
  }
  assert.equal(zql.verify("not json").status, "invalid");
  assert.equal(zql.verify(proof, { challenge: "mine" }).status, "invalid");
});

test("does not judge proofs about unknown snapshots", () => {
  assert.equal(zql.verify(proof, { trustedSnapshots: [] }).status, "untrusted-snapshot");
  const moved = edited((a) => (a.snapshot.height += 1));
  assert.equal(zql.verify(moved).status, "untrusted-snapshot");
  // Trusting the altered snapshot does not help: the proof is bound to the original.
  const trustedSnapshots = [JSON.parse(moved).snapshot];
  assert.equal(zql.verify(moved, { trustedSnapshots }).status, "invalid");
});
