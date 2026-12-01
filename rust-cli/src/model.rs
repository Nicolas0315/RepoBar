use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Repository {
    full_name: String,
    #[serde(rename(deserialize = "html_url"))]
    url: String,
    default_branch: String,
    visibility: String,
    archived: bool,
    fork: bool,
    pushed_at: Option<String>,
    #[serde(rename(deserialize = "stargazers_count"))]
    stars: u64,
    #[serde(rename(deserialize = "open_issues_count"))]
    open_issues_and_pulls: u64,
}

impl fmt::Display for Repository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flags = match (self.archived, self.fork) {
            (true, true) => ", archived fork",
            (true, false) => ", archived",
            (false, true) => ", fork",
            (false, false) => "",
        };
        writeln!(f, "{} ({})", one_line(&self.full_name), one_line(&self.url))?;
        writeln!(f, "Visibility  {}{flags}", one_line(&self.visibility))?;
        writeln!(f, "Branch      {}", one_line(&self.default_branch))?;
        writeln!(f, "Last push   {}", optional(&self.pushed_at))?;
        writeln!(f, "Stars       {}", self.stars)?;
        write!(f, "Open issues and PRs  {}", self.open_issues_and_pulls)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Issue {
    number: u64,
    title: String,
    #[serde(rename(deserialize = "html_url"))]
    url: String,
    updated_at: String,
    #[serde(rename(deserialize = "user"), deserialize_with = "author", default)]
    author: Option<String>,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "#{}  {}  {}  {}  {}",
            self.number,
            one_line(&self.title),
            optional(&self.author),
            one_line(&self.updated_at),
            one_line(&self.url)
        )
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Pull {
    #[serde(flatten)]
    issue: Issue,
    draft: bool,
    head: PullRef,
    base: PullRef,
}

impl fmt::Display for Pull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}  {} → {}",
            if self.draft { "[draft] " } else { "" },
            self.issue,
            one_line(&self.head.branch),
            one_line(&self.base.branch)
        )
    }
}

#[derive(Deserialize, Serialize)]
struct PullRef {
    #[serde(rename(deserialize = "ref"))]
    branch: String,
    sha: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Run {
    id: u64,
    name: Option<String>,
    head_branch: Option<String>,
    head_sha: String,
    status: String,
    conclusion: Option<String>,
    event: String,
    #[serde(rename(deserialize = "html_url"))]
    url: String,
    updated_at: String,
}

impl fmt::Display for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}  {}  {}  {} ({})  {}  {}",
            one_line(&self.status),
            optional(&self.conclusion),
            optional(&self.name),
            optional(&self.head_branch),
            one_line(&self.head_sha),
            one_line(&self.updated_at),
            one_line(&self.url)
        )
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Release {
    #[serde(rename(deserialize = "tag_name"))]
    tag: String,
    name: Option<String>,
    prerelease: bool,
    draft: bool,
    published_at: Option<String>,
    #[serde(rename(deserialize = "html_url"))]
    url: String,
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = if self.draft {
            "draft"
        } else if self.prerelease {
            "prerelease"
        } else {
            "release"
        };
        write!(
            f,
            "{}  {}  {}  {}  {}",
            one_line(&self.tag),
            kind,
            optional(&self.name),
            optional(&self.published_at),
            one_line(&self.url)
        )
    }
}

fn author<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    struct User {
        login: String,
    }

    Ok(Option::<User>::deserialize(deserializer)?.map(|user| user.login))
}

fn optional(text: &Option<String>) -> String {
    one_line(text.as_deref().unwrap_or("-"))
}

fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
