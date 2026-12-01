mod github;
mod model;

use std::{
    fmt,
    io::{self, Write},
    process::ExitCode,
};

use clap::{Args, Parser, Subcommand};
use github::{GhFailure, Github, Result};
use model::{Issue, Pull, Release, Repository, Run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Query public repos anonymously. The default uses gh on PATH.
    #[arg(long, global = true)]
    public: bool,

    /// Write JSON for scripts and agents
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    query: Query,
}

#[derive(Subcommand)]
enum Query {
    /// Show repository metadata and the combined open issue and PR count
    Repo {
        #[arg(value_parser = repository)]
        repo: String,
    },
    /// List recently updated open pull requests
    Pulls(ListArgs),
    /// List recently updated open issues
    Issues(ListArgs),
    /// List recent GitHub Actions workflow runs
    Ci {
        #[command(flatten)]
        list: ListArgs,

        /// Show workflow runs for this full, 40-character commit SHA
        #[arg(long, value_parser = sha)]
        sha: Option<String>,
    },
    /// List recent releases
    Releases(ListArgs),
}

#[derive(Args)]
struct ListArgs {
    #[arg(value_parser = repository)]
    repo: String,

    /// Maximum number of results
    #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
    limit: u32,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let github = Github::new(cli.public);

    match run(cli, &github, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("repobar-rs: {err}");
            if err
                .downcast_ref::<GhFailure>()
                .is_some_and(GhFailure::is_budget_hold)
            {
                ExitCode::from(75)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn run(cli: Cli, github: &Github, out: &mut dyn Write) -> Result<()> {
    match cli.query {
        Query::Repo { repo } => {
            let summary: Repository = github.get(&format!("repos/{repo}"))?;
            if cli.json {
                write_json(out, &summary)?;
            } else {
                writeln!(out, "{summary}")?;
            }
        }
        Query::Pulls(ListArgs { repo, limit }) => {
            let pulls: Vec<Pull> = github.get(&format!(
                "repos/{repo}/pulls?state=open&sort=updated&direction=desc&per_page={limit}"
            ))?;
            write_list(out, cli.json, &repo, "pulls", &pulls)?;
        }
        Query::Issues(ListArgs { repo, limit }) => {
            let issues = fetch_issues(github, &repo, limit as usize)?;
            write_list(out, cli.json, &repo, "issues", &issues)?;
        }
        Query::Ci {
            list: ListArgs { repo, limit },
            sha,
        } => {
            let mut endpoint = format!("repos/{repo}/actions/runs?per_page={limit}");
            if let Some(sha) = sha {
                endpoint.push_str(&format!("&head_sha={sha}"));
            }

            #[derive(Deserialize)]
            struct WorkflowRuns {
                workflow_runs: Vec<Run>,
            }
            let response: WorkflowRuns = github.get(&endpoint)?;
            write_list(out, cli.json, &repo, "runs", &response.workflow_runs)?;
        }
        Query::Releases(ListArgs { repo, limit }) => {
            let releases: Vec<Release> =
                github.get(&format!("repos/{repo}/releases?per_page={limit}"))?;
            write_list(out, cli.json, &repo, "releases", &releases)?;
        }
    }

    Ok(())
}

fn fetch_issues(github: &Github, repo: &str, limit: usize) -> Result<Vec<Issue>> {
    const PAGE_SIZE: usize = 100;
    const PAGE_LIMIT: usize = 10;

    let mut issues = Vec::with_capacity(limit);
    for page in 1..=PAGE_LIMIT {
        // GitHub's issues collection includes pull requests.
        let entries: Vec<Value> = github.get(&format!(
            "repos/{repo}/issues?state=open&sort=updated&direction=desc&per_page={PAGE_SIZE}&page={page}"
        ))?;
        let last_page = entries.len() < PAGE_SIZE;
        let to_fetch = limit - issues.len();
        for entry in entries
            .into_iter()
            .filter(|entry| entry.get("pull_request").is_none())
            .take(to_fetch)
        {
            issues.push(serde_json::from_value(entry)?);
        }
        if issues.len() == limit || last_page {
            return Ok(issues);
        }
    }

    Err(format!("scanned {PAGE_LIMIT} issues pages without reaching the requested limit").into())
}

fn write_list<T: Serialize + fmt::Display>(
    out: &mut dyn Write,
    json: bool,
    repo: &str,
    key: &str,
    items: &[T],
) -> Result<()> {
    if json {
        write_json(
            out,
            &json!({"repo": format!("https://github.com/{repo}"), "count": items.len(), (key): items}),
        )?;
    } else {
        writeln!(out, "{repo} — {} {key}", items.len())?;
        for item in items {
            writeln!(out, "{item}")?;
        }
    }
    Ok(())
}

fn write_json(out: &mut dyn Write, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *out, value)?;
    writeln!(out)?;
    Ok(())
}

fn repository(value: &str) -> std::result::Result<String, &'static str> {
    let (owner, name) = value.split_once('/').ok_or("expected GitHub OWNER/REPO")?;
    if owner.is_empty()
        || !owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        || matches!(name, "" | "." | "..")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err("expected GitHub OWNER/REPO");
    }
    Ok(value.to_owned())
}

fn sha(value: &str) -> std::result::Result<String, &'static str> {
    if value.len() != 40 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("expected a full 40-character commit SHA");
    }
    Ok(value.to_ascii_lowercase())
}
