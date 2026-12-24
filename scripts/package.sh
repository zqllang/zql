#!/usr/bin/env bash
# Build the files offered for download into apps/web/public/downloads.
# Run `npm run build:wasm` and `npm run build:sdk` first.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/rust-env.sh

version=$(sed -n '/^\[workspace.package\]/,/^$/s/^version = "\(.*\)"/\1/p' Cargo.toml)
out=apps/web/public/downloads
staging=target/package
rm -rf "$out" "$staging"
mkdir -p "$out" "$staging"

archive() {
  tar --sort=name --owner=0 --group=0 --numeric-owner -C "$staging" -czf "$out/$1.tar.gz" "$1"
}

cargo build --release --locked -p zql-cli
cli="zql-$version-x86_64-linux"
mkdir "$staging/$cli"
cp target/release/zql LICENSE README.md examples/unspent-note.zql "$staging/$cli/"
archive "$cli"

source="zql-$version-source"
mkdir "$staging/$source"
git ls-files -z --cached --others --exclude-standard |
  xargs -0 cp --parents -t "$staging/$source"
archive "$source"

cp LICENSE packages/sdk/
npm pack --silent -w @zql/sdk --pack-destination "$out" >/dev/null

if grep -rqaF "$HOME" "$staging" packages/sdk/wasm packages/sdk/dist; then
  echo "error: a package contains the path of your home directory" >&2
  exit 1
fi
(cd "$out" && sha256sum -- * >SHA256SUMS && cat SHA256SUMS)
