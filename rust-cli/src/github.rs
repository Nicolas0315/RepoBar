use std::{
    error::Error,
    fmt,
    process::{Command, ExitStatus, Stdio},
    time::Duration,
};

use serde::de::DeserializeOwned;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub enum Github {
    Gh,
    Public(ureq::Agent),
}

impl Github {
    pub fn new(public: bool) -> Self {
        if public {
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(20)))
                .https_only(true)
                .build();
            Self::Public(config.into())
        } else {
            Self::Gh
        }
    }

    pub fn get<T: DeserializeOwned>(&self, endpoint: &str) -> Result<T> {
        match self {
            Self::Gh => {
                let output = Command::new("gh")
                    .args(["api", "--hostname", "github.com", "--cache", "5m", endpoint])
                    .env("GH_PROMPT_DISABLED", "1")
                    .env_remove("GH_DEBUG")
                    .env_remove("DEBUG")
                    .stdin(Stdio::null())
                    .stderr(Stdio::inherit())
                    .output()
                    .map_err(|err| format!("could not run the GitHub CLI (gh) on PATH: {err}"))?;

                if !output.status.success() {
                    return Err(GhFailure(output.status).into());
                }
                serde_json::from_slice(&output.stdout)
                    .map_err(|err| format!("invalid GitHub response for {endpoint}: {err}").into())
            }
            Self::Public(agent) => {
                let mut response = agent
                    .get(format!("https://api.github.com/{endpoint}"))
                    .header(
                        "User-Agent",
                        concat!("repobar-rs/", env!("CARGO_PKG_VERSION")),
                    )
                    .header("Accept", "application/vnd.github+json")
                    .call()
                    .map_err(|err| {
                        format!("public GitHub API request failed for {endpoint}: {err}")
                    })?;
                serde_json::from_reader(response.body_mut().as_reader())
                    .map_err(|err| format!("invalid GitHub response for {endpoint}: {err}").into())
            }
        }
    }
}

#[derive(Debug)]
pub struct GhFailure(ExitStatus);

impl GhFailure {
    pub fn is_budget_hold(&self) -> bool {
        self.0.code() == Some(75)
    }
}

impl fmt::Display for GhFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_budget_hold() {
            f.write_str("GitHub API budget is on hold")
        } else {
            write!(f, "gh api failed ({})", self.0)
        }
    }
}

impl Error for GhFailure {}
