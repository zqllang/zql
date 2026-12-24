import { type Snapshot, type TreeState, type VerifyOptions, Zql } from "@zql/sdk";

/** Operations the page can ask for. Each runs inside this worker. */
const operations = {
  compile: (zql: Zql, source: string) => zql.compile(source),
  verify: (zql: Zql, artifact: string, options?: VerifyOptions) => zql.verify(artifact, options),
  pinnedSnapshots: (zql: Zql) => zql.pinnedSnapshots(),
  checkSnapshot: (zql: Zql, snapshot: Snapshot, state: TreeState) =>
    zql.checkSnapshot(snapshot, state),
};

export type Operations = typeof operations;

const ready = Zql.load();

self.onmessage = async ({ data }: MessageEvent<{ id: number; name: string; args: unknown[] }>) => {
  const { id, name, args } = data;
  try {
    const operation = operations[name as keyof Operations] as (
      zql: Zql,
      ...args: unknown[]
    ) => unknown;
    self.postMessage({ id, value: operation(await ready, ...args) });
  } catch (error) {
    self.postMessage({ id, error: error instanceof Error ? error.message : String(error) });
  }
};
