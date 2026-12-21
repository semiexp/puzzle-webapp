use solver::model::SolveOptions;
use solver::puzzle::Puzzle;

use serde::Deserialize;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufReader};
use std::num::NonZeroUsize;
use std::process::ExitCode;

#[derive(Deserialize)]
struct Problem {
    #[serde(flatten)]
    puzzle: Puzzle,
    #[serde(flatten)]
    options: SolveOptions,
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut input = None;
    let mut targets_per_pool = None;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "--help" | "-h") {
            println!(
                "solver [--targets-per-pool N] [puzz.link の URL | 問題.json]\n入力元を省略すると標準入力から問題 JSON を読みます。\n--targets-per-pool N  各プールで最小化する対象の上限（1 以上）。JSON の search.targets_per_pool より優先します。"
            );
            return Ok(());
        }
        let value = if arg == "--targets-per-pool" {
            args.next()
                .ok_or("--targets-per-pool に値を指定してください。")?
        } else if let Some(value) = arg.strip_prefix("--targets-per-pool=") {
            value.to_owned()
        } else {
            if input.replace(arg).is_some() {
                return Err("問題の URL またはファイルを 1 つ指定してください。".into());
            }
            continue;
        };
        targets_per_pool = Some(
            value
                .parse::<NonZeroUsize>()
                .map_err(|_| "--targets-per-pool には 1 以上の整数を指定してください。")?
                .get(),
        );
    }
    let Problem {
        puzzle,
        mut options,
    } = match input.as_deref() {
        Some(url) if url.starts_with("https://") || url.starts_with("http://") => Problem {
            puzzle: Puzzle::from_url(url)?,
            options: SolveOptions::default(),
        },
        Some(path) => serde_json::from_reader(BufReader::new(File::open(path)?))?,
        None => serde_json::from_reader(io::stdin().lock())?,
    };
    if let Some(limit) = targets_per_pool {
        options.search.targets_per_pool = limit;
    }
    let trace = puzzle.build(&options)?.solve(options.search)?;
    serde_json::to_writer(io::stdout().lock(), &trace)?;
    println!();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("solver: {e}");
            ExitCode::FAILURE
        }
    }
}
