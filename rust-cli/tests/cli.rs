#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Output},
};

use serde_json::{Value, json};

fn with_fake_gh(args: &[&str], script: &str) -> Output {
    let bin = tempfile::tempdir().unwrap();
    let gh = bin.path().join("gh");
    fs::write(&gh, format!("#!/bin/sh\n{script}")).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    Command::new(env!("CARGO_BIN_EXE_repobar-rs"))
        .args(args)
        .env("PATH", bin.path())
        .env("GH_DEBUG", "api")
        .output()
        .unwrap()
}

fn output_json(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn preserves_budget_exit_without_fallback() {
    let output = with_fake_gh(
        &["pulls", "owner/repo", "--limit", "7", "--json"],
        r#"
        test "$1 $2 $3 $4 $5" = "api --hostname github.com --cache 5m" || exit 8
        test "${GH_DEBUG-unset}" = unset && test "$GH_PROMPT_DISABLED" = 1 || exit 9
        test "$6" = "repos/owner/repo/pulls?state=open&sort=updated&direction=desc&per_page=7" || exit 10
        printf 'budget hold until 17:00\n' >&2
        exit 75
        "#,
    );
    assert_eq!(output.status.code(), Some(75));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("budget hold until 17:00"));
}

#[test]
fn issues_skip_prs_and_continue_to_next_page() {
    let output = with_fake_gh(
        &["issues", "owner/repo", "--limit", "1", "--json"],
        r#"
        case "$6" in
          'repos/owner/repo/issues?state=open&sort=updated&direction=desc&per_page=100&page=1')
            printf '['
            i=0
            while [ "$i" -lt 100 ]; do
              if [ "$i" -ne 0 ]; then printf ','; fi
              printf '{"pull_request":{}}'
              i=$((i + 1))
            done
            printf ']'
            ;;
          'repos/owner/repo/issues?state=open&sort=updated&direction=desc&per_page=100&page=2')
            printf '%s' '[{"number":42,"title":"Track benchmark","html_url":"https://github.com/owner/repo/issues/42","updated_at":"2026-11-30T09:45:15Z","user":{"login":"a-maintainer"},"body":"Not part of the summary"}]'
            ;;
          *) exit 8 ;;
        esac
        "#,
    );
    let result = output_json(output);
    assert_eq!(result["repo"], "https://github.com/owner/repo");
    assert_eq!(result["count"], 1);
    assert_eq!(
        result["issues"],
        json!([{
            "number": 42,
            "title": "Track benchmark",
            "url": "https://github.com/owner/repo/issues/42",
            "updatedAt": "2026-11-30T09:45:15Z",
            "author": "a-maintainer"
        }])
    );
}

#[test]
fn ci_uses_exact_head_and_preserves_pending_conclusion() {
    let output = with_fake_gh(
        &[
            "ci",
            "owner/repo",
            "--limit",
            "2",
            "--sha",
            "0123456789abcdef0123456789ABCDEF01234567",
            "--json",
        ],
        r#"
        test "$6" = "repos/owner/repo/actions/runs?per_page=2&head_sha=0123456789abcdef0123456789abcdef01234567" || exit 8
        printf '%s' '{"total_count":1,"workflow_runs":[{"id":12,"name":"CI","head_branch":"main","head_sha":"0123456789abcdef0123456789abcdef01234567","status":"in_progress","conclusion":null,"event":"pull_request","html_url":"https://github.com/owner/repo/actions/runs/12","updated_at":"2026-11-30T09:45:15Z"}]}'
        "#,
    );
    let result = output_json(output);
    assert_eq!(result["count"], 1);
    let run = &result["runs"][0];
    assert_eq!(run["status"], "in_progress");
    assert_eq!(run["conclusion"], Value::Null);
    assert_eq!(run["headSha"], "0123456789abcdef0123456789abcdef01234567");
}

#[test]
fn invalid_repository_and_limit_fail_before_gh() {
    for args in [
        &["repo", "owner/.."][..],
        &["pulls", "owner/repo", "--limit", "101"],
        &["ci", "owner/repo", "--sha", "123"],
    ] {
        let output = with_fake_gh(args, "exit 99");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn pull_summary_exposes_exact_head_without_the_body() {
    let output = with_fake_gh(
        &["pulls", "owner/repo", "--json"],
        r#"
        test "$6" = "repos/owner/repo/pulls?state=open&sort=updated&direction=desc&per_page=20" || exit 8
        printf '%s' '[{"number":9,"title":"Improve deploy diagnostics","html_url":"https://github.com/owner/repo/pull/9","updated_at":"2026-11-30T09:45:15Z","user":null,"body":"Excluded","draft":true,"head":{"ref":"feat/diagnostics","sha":"0123456789abcdef0123456789abcdef01234567"},"base":{"ref":"main","sha":"dddddddddddddddddddddddddddddddddddddddd"}}]'
        "#,
    );
    let result = output_json(output);
    let pull = &result["pulls"][0];
    assert_eq!(pull["draft"], true);
    assert_eq!(pull["author"], Value::Null);
    assert_eq!(pull["head"]["branch"], "feat/diagnostics");
    assert_eq!(
        pull["head"]["sha"],
        "0123456789abcdef0123456789abcdef01234567"
    );
    assert!(pull.get("body").is_none());
}

#[test]
fn repo_labels_combined_count_and_prints_plain_text() {
    let output = with_fake_gh(
        &["repo", "owner/repo"],
        r#"
        test "$6" = "repos/owner/repo" || exit 8
        printf '%s' '{"full_name":"owner/repo","default_branch":"main","visibility":"private","html_url":"https://github.com/owner/repo","archived":false,"fork":false,"pushed_at":null,"stargazers_count":0,"open_issues_count":8}'
        "#,
    );
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Visibility  private"));
    assert!(text.contains("Open issues and PRs  8"));
}

#[test]
fn release_summary_preserves_draft_and_prerelease_flags() {
    let output = with_fake_gh(
        &["releases", "owner/repo", "--limit", "1", "--json"],
        r#"
        test "$6" = "repos/owner/repo/releases?per_page=1" || exit 8
        printf '%s' '[{"tag_name":"v1.0.0-rc.1","html_url":"https://github.com/owner/repo/releases/tag/v1.0.0-rc.1","name":null,"draft":true,"prerelease":true,"published_at":null}]'
        "#,
    );
    let result = output_json(output);
    assert_eq!(result["count"], 1);
    assert_eq!(result["releases"][0]["tag"], "v1.0.0-rc.1");
    assert_eq!(result["releases"][0]["prerelease"], true);
    assert_eq!(result["releases"][0]["draft"], true);
    assert_eq!(result["releases"][0]["publishedAt"], Value::Null);
}
