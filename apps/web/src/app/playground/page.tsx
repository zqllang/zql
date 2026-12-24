import type { Metadata } from "next";

import { Playground } from "@/components/playground";

export const metadata: Metadata = {
  title: "Playground",
  description: "Compile ZQL queries and verify proofs in the browser.",
};

export default function PlaygroundPage() {
  return (
    <>
      <h1 className="visually-hidden">Playground</h1>
      <Playground />
    </>
  );
}
