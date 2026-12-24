use std::fs;
use std::io::{IsTerminal as _, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
use zeroize::Zeroizing;
use zql_lang::{Diagnostic, Report, compile};
use zql_proof::{Artifact, Claim, Network, Snapshot, SnapshotTrust, Verifier, pinned_snapshots};
use zql_prover::{NullifierSet, ProveRequest, ProveStage, WalletSeed};

const MANIFEST_FILE: &str = "snapshot.json";
const NULLIFIER_FILE: &str = "orchard-nullifiers.bin";
const GAP_TREE_FILE: &str = "orchard-gap-tree.bin";

/// Prove facts about shielded Zcash notes without revealing them.
#[derive(Parser)]
#[command(name = "zql", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compile a query and report errors, without proving anything
    Check {
        /// Query file, or `-` for standard input
        query: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Build and check chain snapshots
    #[command(subcommand)]
    Snapshot(SnapshotCommand),
    /// Generate a proof on this machine
    Prove(ProveArgs),
    /// Verify a proof file
    Verify {
        proof: PathBuf,
        /// Trust this snapshot manifest instead of the pinned ones
        #[arg(long, value_name = "FILE")]
        snapshot: Option<PathBuf>,
        /// Require the proof to answer this challenge
        #[arg(long)]
        challenge: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SnapshotCommand {
    /// Read the Orchard pool from a lightwalletd server
    Build {
        #[arg(long)]
        network: NetworkArg,
        /// Block height, inclusive. Use one at least 100 blocks deep
        #[arg(long)]
        height: u64,
        /// Directory to create
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_name = "URL")]
        lightwalletd: Option<String>,
        /// Parallel connections
        #[arg(long, default_value_t = 8, value_parser = clap::value_parser!(u8).range(1..=16))]
        streams: u8,
    },
    /// Recompute a snapshot's roots and compare it with the chain
    Verify {
        /// Directory written by `snapshot build`
        dir: PathBuf,
        #[arg(long, value_name = "URL")]
        lightwalletd: Option<String>,
    },
    /// Print the snapshots this release trusts
    List,
}

#[derive(Args)]
struct ProveArgs {
    /// Query file, or `-` for standard input
    query: PathBuf,
    /// Directory written by `snapshot build`
    #[arg(long, value_name = "DIR")]
    snapshot: PathBuf,
    /// File with a BIP 39 phrase or hex seed. Prompts when omitted
    #[arg(long, value_name = "FILE")]
    seed_file: Option<PathBuf>,
    /// ZIP 32 account index
    #[arg(long, default_value_t = 0)]
    account: u32,
    /// Height of the wallet's first transaction
    #[arg(long, value_name = "HEIGHT")]
    birthday: u64,
    /// Text from the verifier to sign, so the proof cannot be replayed
    #[arg(long)]
    challenge: Option<String>,
    #[arg(long, value_name = "URL")]
    lightwalletd: Option<String>,
    #[arg(long, default_value = "proof.json")]
    out: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
enum NetworkArg {
    Mainnet,
    Testnet,
}

impl From<NetworkArg> for Network {
    fn from(network: NetworkArg) -> Self {
        match network {
            NetworkArg::Mainnet => Self::Mainnet,
            NetworkArg::Testnet => Self::Testnet,
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Command::Check { query, json } => check(&query, json),
        Command::Snapshot(command) => {
            snapshot(command).await?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Prove(args) => prove(args).await,
        Command::Verify {
            proof,
            snapshot,
            challenge,
            json,
        } => verify(&proof, snapshot.as_deref(), challenge.as_deref(), json),
    }
}

fn check(path: &Path, json: bool) -> Result<ExitCode> {
    let source = read_query(path)?;
    let result = compile(&source);
    let code = if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    };
    if json {
        print_json(&Report::compile(&source))?;
    } else {
        match result {
            Ok(plan) => println!("ok: {}", plan.canonical_text()),
            Err(diagnostics) => print_diagnostics(&diagnostics, &source, path),
        }
    }
    Ok(code)
}

async fn snapshot(command: SnapshotCommand) -> Result<()> {
    match command {
        SnapshotCommand::Build {
            network,
            height,
            out,
            lightwalletd,
            streams,
        } => {
            let network = Network::from(network);
            let url = lightwalletd
                .as_deref()
                .unwrap_or(zql_prover::default_lightwalletd(network));
            init_tls()?;
            if out.join(MANIFEST_FILE).exists() {
                bail!("{} already contains a snapshot", out.display());
            }
            eprintln!("Reading Orchard actions up to {network} block {height} from {url}");
            let built =
                zql_prover::build_snapshot(network, height, url, streams.into(), show_progress)
                    .await?;
            eprintln!();
            fs::create_dir_all(&out).with_context(|| format!("cannot create {}", out.display()))?;
            write_file(&out.join(NULLIFIER_FILE), &built.nullifiers.to_bytes())?;
            write_file(&out.join(GAP_TREE_FILE), &built.gap_tree.to_bytes())?;
            let manifest = serde_json::to_string_pretty(&built.snapshot)? + "\n";
            write_file(&out.join(MANIFEST_FILE), manifest.as_bytes())?;
            print!("{manifest}");
        }
        SnapshotCommand::Verify { dir, lightwalletd } => {
            let (snapshot, nullifiers) = read_snapshot_dir(&dir)?;
            nullifiers.check(&snapshot)?;
            println!("ok: nullifier set matches the gap root");
            let url = lightwalletd
                .as_deref()
                .unwrap_or(zql_prover::default_lightwalletd(snapshot.network));
            init_tls()?;
            zql_prover::check_against_chain(&snapshot, url).await?;
            println!("ok: block and note commitment root match {url}");
        }
        SnapshotCommand::List => print_json(&pinned_snapshots())?,
    }
    Ok(())
}

async fn prove(args: ProveArgs) -> Result<ExitCode> {
    let source = read_query(&args.query)?;
    let plan = match compile(&source) {
        Ok(plan) => plan,
        Err(diagnostics) => {
            print_diagnostics(&diagnostics, &source, &args.query);
            return Ok(ExitCode::FAILURE);
        }
    };
    let (snapshot, nullifiers) = read_snapshot_dir(&args.snapshot)?;
    let gap_tree = read_bytes(&args.snapshot.join(GAP_TREE_FILE))?;
    let seed = read_seed(args.seed_file.as_deref())?;
    init_tls()?;

    let artifact = zql_prover::prove(
        ProveRequest {
            plan,
            snapshot: &snapshot,
            nullifiers: &nullifiers,
            gap_tree: &gap_tree,
            seed: &seed,
            account: args.account,
            birthday: args.birthday,
            challenge: args.challenge,
            lightwalletd: args
                .lightwalletd
                .as_deref()
                .unwrap_or(zql_prover::default_lightwalletd(snapshot.network)),
        },
        |stage| {
            eprintln!(
                "{}",
                match stage {
                    ProveStage::ScanningChain => "Scanning for your notes",
                    ProveStage::Proving => "Generating the proof",
                    ProveStage::Verifying => "Verifying the result",
                }
            );
        },
    )
    .await?;
    let json = serde_json::to_string_pretty(&artifact)? + "\n";
    write_file(&args.out, json.as_bytes())?;
    println!("Wrote {}", args.out.display());
    Ok(ExitCode::SUCCESS)
}

fn verify(
    path: &Path,
    snapshot: Option<&Path>,
    challenge: Option<&str>,
    json: bool,
) -> Result<ExitCode> {
    let artifact = Artifact::from_json(&read_text(path)?)?;
    let trust = match snapshot {
        Some(path) => SnapshotTrust::only(vec![read_manifest(path)?]),
        None => SnapshotTrust::pinned(),
    };
    let claim = Verifier::new().verify(&artifact, &trust, challenge)?;
    if json {
        print_json(&claim)?;
    } else {
        print_claim(&claim, challenge.is_some());
    }
    Ok(ExitCode::SUCCESS)
}

fn print_claim(claim: &Claim, challenge_checked: bool) {
    let snapshot = &claim.snapshot;
    println!("VALID");
    println!("  query      {}", claim.query);
    println!("  network    {}", snapshot.network);
    println!("  height     {}", snapshot.height);
    println!("  block      {}", hex::encode(snapshot.block_hash));
    println!("  statement  {}", hex::encode(claim.statement_digest));
    println!("  nullifier  {}", hex::encode(claim.nullifier));
    match &claim.challenge {
        // Debug formatting escapes terminal control characters.
        Some(text) if challenge_checked => println!("  challenge  {text:?} (matched)"),
        Some(text) => println!("  challenge  {text:?} (not checked, pass --challenge)"),
        None => println!("  challenge  none: anyone holding this file can present it"),
    }
}

fn print_diagnostics(diagnostics: &[Diagnostic], source: &str, path: &Path) {
    for diagnostic in diagnostics {
        eprintln!("{}", diagnostic.render(source, &path.display().to_string()));
    }
}

fn show_progress(done: u64, total: u64) {
    let mut stderr = std::io::stderr();
    if stderr.is_terminal() {
        let _ = write!(stderr, "\r{done} / {total} blocks");
        let _ = stderr.flush();
    }
}

fn print_json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn init_tls() -> Result<()> {
    zql_prover::init_tls().map_err(anyhow::Error::msg)
}

fn read_query(path: &Path) -> Result<String> {
    if path == Path::new("-") {
        let mut source = String::new();
        std::io::stdin().read_to_string(&mut source)?;
        return Ok(source);
    }
    read_text(path)
}

fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).with_context(|| format!("cannot read {}", path.display()))
}

fn write_file(path: &Path, contents: &[u8]) -> Result<()> {
    fs::write(path, contents).with_context(|| format!("cannot write {}", path.display()))
}

fn read_manifest(path: &Path) -> Result<Snapshot> {
    serde_json::from_str(&read_text(path)?)
        .with_context(|| format!("{} is not a snapshot manifest", path.display()))
}

fn read_snapshot_dir(dir: &Path) -> Result<(Snapshot, NullifierSet)> {
    let snapshot = read_manifest(&dir.join(MANIFEST_FILE))?;
    let nullifiers = NullifierSet::from_bytes(&read_bytes(&dir.join(NULLIFIER_FILE))?)?;
    Ok((snapshot, nullifiers))
}

/// Read the wallet secret from a file or a hidden prompt. It is deliberately
/// not accepted as an argument, where other processes could see it.
fn read_seed(path: Option<&Path>) -> Result<WalletSeed> {
    let secret = Zeroizing::new(match path {
        Some(path) => read_text(path)?,
        None => rpassword::prompt_password("BIP 39 phrase or hex seed (not shown): ")
            .context("cannot read the seed; use --seed-file when there is no terminal")?,
    });
    Ok(WalletSeed::parse(&secret)?)
}
