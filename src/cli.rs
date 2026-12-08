use std::{env, path::Path, process::ExitCode, thread, time::Duration};
use superfilesync::{Job, app_dir, apply, compare, read_json};
const HELP: &str = "sfs compare JOB.json
sfs sync JOB.json --yes
sfs batch JOB1.json JOB2.json ... --yes
sfs watch JOB.json --interval SECONDS --yes
sfs schedule list
sfs schedule set JOB.json daily|weekdays HH:MM [--signed-out] --yes
sfs schedule remove JOB.json --yes

Compare leaves your selected folders untouched. Other commands calculate and apply
a fresh plan. Batch stops at the first error. Watch polls and stops on conflicts
or errors. Press Ctrl+C to exit. Exit codes: 0 success, 1 error, 2 conflicts.";
fn job(path: &str, sync: bool, repeating: bool) -> Result<(), String> {
    let j: Job = read_json(Path::new(path))?;
    let plan = compare(&j, &app_dir()?)?;
    if repeating && plan.rows.is_empty() && !plan.needs_baseline() {
        return Ok(());
    }
    println!("Job: {path}");
    for e in &plan.skipped {
        eprintln!("Skipped\t{}\t{}\t{}", e.side, e.path, e.reason);
    }
    for r in &plan.rows {
        println!("{}\t{}\t{}", r.action.label(), r.path, r.reason)
    }
    println!(
        "{} actions, {} conflicts, {} bytes to copy",
        plan.rows.len(),
        plan.conflicts(),
        plan.bytes()
    );
    if plan.conflicts() > 0 {
        return Err("Unresolved conflicts".into());
    }
    if sync {
        apply(&plan, |i, total, p| eprintln!("[{i}/{total}] {p}"))?
    }
    Ok(())
}
fn run(args: &[String]) -> Result<(), String> {
    if args.first().is_some_and(|x| x == "schedule") {
        use superfilesync::schedule;
        let rows = match &args[1..] {
            [a] if a == "list" => schedule::list()?,
            [a, p, y] if a == "remove" && y == "--yes" => schedule::remove(Path::new(p))?,
            [a, p, c, t, rest @ ..]
                if a == "set" && (rest == ["--yes"] || rest == ["--signed-out", "--yes"]) =>
            {
                let cadence = match c.as_str() {
                    "daily" => "Daily",
                    "weekdays" => "Weekdays",
                    _ => return Err(HELP.into()),
                };
                schedule::save(Path::new(p), cadence, t, rest.len() == 2)?
            }
            _ => return Err(HELP.into()),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    match args {
        [] => {
            println!("{HELP}");
            Ok(())
        }
        [a] if a == "--help" || a == "-h" => {
            println!("{HELP}");
            Ok(())
        }
        [a] if a == "--version" => {
            println!("SuperFileSync {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [a, p] if a == "compare" => job(p, false, false),
        [a, p, y] if a == "sync" && y == "--yes" => job(p, true, false),
        [a, paths @ .., y] if a == "batch" && y == "--yes" && !paths.is_empty() => {
            for p in paths {
                job(p, true, false)?
            }
            Ok(())
        }
        [a, p, flag, n, y] if a == "watch" && flag == "--interval" && y == "--yes" => {
            let n: u64 = n
                .parse()
                .map_err(|_| "Interval must be a positive integer in seconds")?;
            if n == 0 {
                return Err("Interval must be positive".into());
            }
            job(p, true, false)?;
            loop {
                thread::sleep(Duration::from_secs(n));
                job(p, true, true)?;
            }
        }
        _ => Err(HELP.into()),
    }
}
fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(if e == "Unresolved conflicts" { 2 } else { 1 })
        }
    }
}
