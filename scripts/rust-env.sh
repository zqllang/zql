# Sourced by the build scripts. Keeps local directory names out of published
# binaries, where panic messages would otherwise contain them.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup --remap-path-prefix=$PWD=/zql"
