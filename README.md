# ZQL

A query language for the shielded economy. [Website](https://zql-five.vercel.app) · [Playground](https://zql-five.vercel.app/playground) · [Documentation](https://zql-five.vercel.app/docs)

ZQL compiles SQL-like queries into zero-knowledge proofs about shielded Zcash notes.

```sql
PROVE EXISTS note
FROM zcash.orchard
WHERE note.unspent = true
  AND note.value >= 500_000_000;
```

A proof of this query shows that its maker controls an Orchard note that was unspent at a given block and holds at least 5 ZEC. It does not reveal the note, its exact value or its address. The minimum value is optional. The compiler rejects queries that cannot be proven and says why.

**ZQL has not been audited, and neither has [ZAIR](https://github.com/equilibriumco/zair), the proof system it uses.** It has been tested on the Zcash testnet only.

## Use it

```sh
cargo install --locked --path crates/zql-cli

zql check examples/unspent-note.zql
zql verify apps/web/public/example-proof.json

zql snapshot build --network testnet --height 4300000 --out snap
zql prove examples/unspent-note.zql --snapshot snap --birthday <height>
```

Proving needs a wallet that already holds an Orchard note. `zql prove` prompts for its seed phrase, and the phrase never leaves that process. See the [documentation](https://zql-five.vercel.app/docs).

## Layout

| Path | Contents |
| --- | --- |
| `crates/zql-lang` | Lexer, parser, type checker, planner |
| `crates/zql-proof` | Proof file format, statement binding, verifier |
| `crates/zql-prover` | Snapshot builder and prover. Uses the network and wallet keys |
| `crates/zql-cli` | The `zql` command |
| `crates/zql-wasm` | WebAssembly bindings for the compiler and verifier |
| `packages/sdk` | `@zql/sdk` for browsers and Node.js |
| `apps/web` | Website, playground and documentation |
| `snapshots/pinned.json` | Snapshots that verifiers trust by default |

## Develop

You need rustup, a C compiler and Node.js 22 or later.

```sh
npm install
npm run build:wasm
npm run build:sdk
npm run dev
```

Tests:

```sh
cargo test --release
npm test
```

`npm test` runs the website tests against a production build in Chromium. Run `npm run build:web` first, then either `npx playwright-core install chromium` or set `CHROMIUM_PATH` to an installed browser.

## Publish the website

`npm run package` builds the CLI, source and SDK archives that the documentation links to. Then run `npm run build:web`. The build host needs the generated files in `packages/sdk/wasm`, `packages/sdk/dist` and `apps/web/public/downloads`.

## License

MIT
