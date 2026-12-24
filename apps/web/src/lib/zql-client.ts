import type { Operations } from "./zql.worker";

type Reply = { id: number; value?: unknown; error?: string };
type Pending = { resolve: (value: never) => void; reject: (error: Error) => void };
type Tail<T> = T extends (first: never, ...rest: infer Rest) => unknown ? Rest : never;

/** A ZQL instance in a web worker. The module loads on the first call. */
class ZqlClient {
  #worker: Worker | undefined;
  #pending = new Map<number, Pending>();
  #nextId = 0;

  call<Name extends keyof Operations>(
    name: Name,
    ...args: Tail<Operations[Name]>
  ): Promise<ReturnType<Operations[Name]>> {
    this.#worker ??= this.#start();
    const id = this.#nextId++;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      this.#worker?.postMessage({ id, name, args });
    });
  }

  #start(): Worker {
    const worker = new Worker(new URL("./zql.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const pending = this.#pending.get(data.id);
      this.#pending.delete(data.id);
      if (data.error === undefined) pending?.resolve(data.value as never);
      else pending?.reject(new Error(data.error));
    };
    worker.onerror = () => {
      for (const { reject } of this.#pending.values()) {
        reject(new Error("The ZQL module failed to load. Reload the page to try again."));
      }
      this.#pending.clear();
      this.#worker = undefined;
    };
    return worker;
  }
}

/** Compiling must stay responsive while a proof is being verified. */
export const compiler = new ZqlClient();
export const verifier = new ZqlClient();
