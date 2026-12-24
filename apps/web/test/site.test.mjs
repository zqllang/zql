// End-to-end tests against the production build. Run `npm run build` first.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { chromium } from "playwright-core";

const PORT = Number(process.env.PORT ?? 4518);
const ORIGIN = `http://localhost:${PORT}`;
const PAGES = [
  "/",
  "/playground",
  "/verify",
  "/docs",
  "/docs/language",
  "/docs/queries",
  "/docs/snapshots",
  "/docs/cli",
  "/docs/sdk",
  "/docs/verification",
  "/docs/security",
];
const example = await readFile(new URL("../public/example-proof.json", import.meta.url), "utf8");

let server;
let browser;

before(async () => {
  server = spawn(process.execPath, [nextBin(), "start", "-p", String(PORT)], {
    cwd: new URL("..", import.meta.url),
    stdio: "inherit",
  });
  for (let attempt = 0; ; attempt += 1) {
    if (await fetch(ORIGIN).then((response) => response.ok, () => false)) break;
    if (attempt === 50) throw new Error("The website did not start");
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
});

after(async () => {
  await browser?.close();
  server?.kill();
});

function nextBin() {
  return new URL(import.meta.resolve("next/dist/bin/next")).pathname;
}

/** Open a page that fails the test on script errors. Returns the requests it makes. */
async function open(path, viewport = { width: 1280, height: 800 }) {
  const page = await browser.newPage({ viewport });
  const problems = [];
  const requests = [];
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("console", (message) => message.type() === "error" && problems.push(message.text()));
  page.on("request", (request) => requests.push(request));
  await page.goto(ORIGIN + path, { waitUntil: "networkidle" });
  return { page, problems, requests };
}

async function verifyFile(page, artifact, challenge = "") {
  await page.getByLabel("Proof file").setInputFiles({
    name: "proof.json",
    mimeType: "application/json",
    buffer: Buffer.from(artifact),
  });
  await page.getByText("proof.json", { exact: true }).waitFor();
  await page.getByLabel("Expected challenge").fill(challenge);
  await page.getByRole("button", { name: "Verify proof" }).click();
  const status = page.getByRole("status").filter({ hasNotText: "Verifying" });
  await status.waitFor({ timeout: 60_000 });
  return status.innerText();
}

for (const width of [1280, 360]) {
  test(`pages load without errors or sideways scrolling at ${width}px`, async () => {
    const links = new Set();
    for (const path of PAGES) {
      const { page, problems } = await open(path, { width, height: 800 });
      assert.deepEqual(problems, [], path);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      assert.equal(overflow, 0, path);
      for (const href of await page.locator("a[href^='/']").evaluateAll((all) =>
        all.map((link) => link.getAttribute("href")),
      )) {
        links.add(href);
      }
      await page.close();
    }
    for (const link of links) {
      const response = await fetch(ORIGIN + link);
      assert.equal(response.status, 200, link);
      const [, id] = link.split("#");
      if (id) assert.ok((await response.text()).includes(`id="${id}"`), link);
    }
  });
}

test("a real proof verifies in the browser and is not uploaded", async () => {
  const { page, problems, requests } = await open("/verify");
  const before = requests.length;
  const verdict = await verifyFile(page, example, "zql minimum value test");
  assert.match(verdict, /^Valid proof/);
  assert.match(verdict, /holds at least 0\.1 TAZ/);
  assert.match(verdict, /note\.unspent = true AND note\.value >= 10000000;/);
  // Only the verifier itself is fetched after the file is chosen.
  for (const request of requests.slice(before)) {
    assert.equal(request.method(), "GET");
    assert.match(new URL(request.url()).pathname, /^\/_next\/static\/|^\/$|^blob:/);
  }
  assert.deepEqual(problems, []);
  await page.close();
});

test("altered proofs are rejected in the browser", async () => {
  const { page } = await open("/verify");
  const edited = (edit) => {
    const artifact = JSON.parse(example);
    edit(artifact);
    return JSON.stringify(artifact);
  };
  const flip = (hex) => (Number.parseInt(hex[0], 16) ^ 1).toString(16) + hex.slice(1);
  const cases = [
    [edited((a) => (a.proof.zkproof = flip(a.proof.zkproof))), "", /^Not valid/],
    [edited((a) => (a.proof.nullifier = flip(a.proof.nullifier))), "", /^Not valid/],
    [edited((a) => (a.challenge = "another challenge")), "", /^Not valid/],
    [edited((a) => (a.query = a.query.replace("10000000", "20000000"))), "", /^Not valid/],
    [edited((a) => (a.snapshot.height += 1)), "", /^Unknown snapshot/],
    [example, "another challenge", /^Not valid/],
    ["{}", "", /^Not valid/],
  ];
  for (const [artifact, challenge, expected] of cases) {
    assert.match(await verifyFile(page, artifact, challenge), expected);
  }
  await page.close();
});

test("the homepage demo accepts the proof and rejects a larger claim", async () => {
  const { page, problems } = await open("/");
  await page.getByRole("button", { name: "Claim 1 TAZ instead" }).click();
  await page.getByRole("heading", { name: "Not valid" }).waitFor({ timeout: 60_000 });
  await page.getByRole("button", { name: "Verify: at least 0.1 TAZ" }).click();
  await page.getByRole("heading", { name: "Valid proof" }).waitFor({ timeout: 60_000 });
  assert.deepEqual(problems, []);
  await page.close();
});

test("the playground compiles, reports errors and verifies", async () => {
  const { page, problems } = await open("/playground");
  await page.locator(".monaco-editor .view-line").first().waitFor();
  const run = async (command, expected) => {
    await page.getByLabel("zql", { exact: true }).fill(command);
    await page.keyboard.press("Enter");
    await page.getByRole("log").getByText(expected).last().waitFor({ timeout: 60_000 });
  };
  await run("check", /^ok: PROVE EXISTS note/);
  await run("verify", /^No proof imported/);
  await page.getByRole("button", { name: "Load example" }).click();
  await page.getByRole("log").getByText(/^Imported/).waitFor();
  await run("verify", /^VALID/);
  await run("prove", /your machine only/);
  await run("mine", /^Unknown command: mine/);

  await page.locator(".monaco-editor .view-lines").click();
  const query = "PROVE EXISTS note FROM zcash.sapling\nWHERE note.unspent = true;";
  // Fast typing must not be overwritten. At normal speed, suggestions are open
  // when Enter is pressed.
  for (const delay of [0, 60]) {
    await page.keyboard.press("ControlOrMeta+A");
    await page.keyboard.type(query, { delay });
    await page.waitForTimeout(500);
    const lines = await page.locator(".monaco-editor .view-line").allInnerTexts();
    assert.equal(lines.join("\n").replaceAll("\u00a0", " "), query);
  }
  await page.keyboard.press("Escape");
  await page.getByText("1 error").waitFor();
  await page.locator(".squiggly-error").waitFor();
  await run("check", /^error\[ZQL502\]/);
  assert.deepEqual(problems, []);
  await page.close();
});

test("the contract address copies exactly", async () => {
  const { page, problems } = await open("/", { width: 360, height: 800 });
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  const buttons = page.getByRole("button", { name: /contract address/ });
  assert.equal(await buttons.count(), 2);
  for (const button of await buttons.all()) {
    await page.evaluate(() => navigator.clipboard.writeText(""));
    await button.click();
    await button.getByText("Copied").waitFor();
    assert.equal(
      await page.evaluate(() => navigator.clipboard.readText()),
      "5ruKxZJe5hvs5REhyrkQKHE1ztEXHSAd6EyKiqBZpump",
    );
  }
  assert.deepEqual(problems, []);
  await page.close();
});

test("the chain API only serves pinned snapshots", async () => {
  for (const query of ["", "?network=testnet&height=5", "?network=mainnet&height=4300000"]) {
    assert.equal((await fetch(`${ORIGIN}/api/tree-state${query}`)).status, 404, query);
  }
});
