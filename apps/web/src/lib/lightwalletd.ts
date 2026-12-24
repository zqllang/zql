import "server-only";

import * as grpc from "@grpc/grpc-js";
import { fromJSON } from "@grpc/proto-loader";
import type { Network, TreeState } from "@zql/sdk";

const SERVERS: Record<Network, string> = {
  mainnet: "zec.rocks:443",
  testnet: "testnet.zec.rocks:443",
};

/** The one call used here, from lightwallet-protocol's `service.proto`. */
const definition = fromJSON({
  nested: {
    cash: {
      nested: {
        BlockID: { fields: { height: { type: "uint64", id: 1 } } },
        TreeState: {
          fields: {
            hash: { type: "string", id: 3 },
            time: { type: "uint32", id: 4 },
            orchardTree: { type: "string", id: 6 },
          },
        },
        CompactTxStreamer: {
          methods: {
            GetTreeState: { requestType: "BlockID", responseType: "TreeState", comment: "" },
          },
        },
      },
    },
  },
});

type Method = grpc.MethodDefinition<{ height: number }, TreeState>;
const method = (definition["cash.CompactTxStreamer"] as unknown as { GetTreeState: Method })
  .GetTreeState;
const PATH = "/cash.z.wallet.sdk.rpc.CompactTxStreamer/GetTreeState";

/** Read the state of the commitment trees at a block from a public server. */
export function fetchTreeState(
  network: Network,
  height: number,
): Promise<{ server: string; state: TreeState }> {
  const server = SERVERS[network];
  const client = new grpc.Client(server, grpc.credentials.createSsl());
  return new Promise<{ server: string; state: TreeState }>((resolve, reject) => {
    client.makeUnaryRequest(
      PATH,
      method.requestSerialize,
      method.responseDeserialize,
      { height },
      { deadline: Date.now() + 10_000 },
      (error, state) => (state ? resolve({ server, state }) : reject(error)),
    );
  }).finally(() => client.close());
}
