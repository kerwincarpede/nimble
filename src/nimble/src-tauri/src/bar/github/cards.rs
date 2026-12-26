use serde::Serialize;
use serde_json::Value;

use super::safe_link;
use crate::bar::ai_usage::providers::reset::timestamp;

pub(super) const HISTORY: usize = 10;
const PULL_REQUESTS: usize = 100;
const REVIEWERS: usize = 20;

const FRAGMENT: &str = "fragment Card on Repository { nameWithOwner url pushedAt \
defaultBranchRef { name target { ... on Commit { history(first: 10) { nodes { oid url \
statusCheckRollup { state contexts(first: 30) { pageInfo { hasNextPage } nodes { \
... on CheckRun { name conclusion completedAt url checkSuite { workflowRun { url workflow { name } } } } \
... on StatusContext { context state createdAt targetUrl } } } } \
checkSuites(first: 20) { nodes { status conclusion updatedAt \
workflowRun { url workflow { name } } } } } } } } } \
pullRequests(states: [OPEN], first: 100, orderBy: {field: UPDATED_AT, direction: DESC}) { totalCount \
pageInfo { hasNextPage } nodes { number url isDraft viewerDidAuthor statusCheckRollup { state } \
reviewRequests(first: 20) { pageInfo { hasNextPage } nodes { requestedReviewer { ... on User { login } } } } } } \
issues(states: [OPEN], first: 1) { totalCount }";

const ASSIGNED: &str =
    " mine: issues(states: [OPEN], first: 1, filterBy: {assignee: $login}) { totalCount }";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Check {
    Passed,
    Running,
    Failed,
}

fn check(state: &Value) -> Option<Check> {
    match state.as_str()? {
        "SUCCESS" => Some(Check::Passed),
        "PENDING" | "EXPECTED" => Some(Check::Running),
        "FAILURE" | "ERROR" => Some(Check::Failed),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Commit {
    pub oid: String,
    pub url: String,
    pub check: Option<Check>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Failing {
    pub name: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PullRequest {
    pub number: u64,
    pub url: String,
    pub draft: bool,
    pub check: Option<Check>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Card {
    pub name: String,
    pub url: String,
    pub pushed_at: Option<i64>,
    pub branch: Option<String>,
    pub commits: Vec<Commit>,
    pub building: bool,
    pub broken_since: Option<i64>,
    pub broken_at_least: bool,
    pub failing: Option<Failing>,
    pub pull_requests: u64,
    pub drafts: u64,
    pub reviews: Vec<PullRequest>,
    pub yours: Vec<PullRequest>,
    pub partial: bool,
    pub issues: u64,
    pub assigned: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub name: String,
    pub card: Option<Card>,
}

pub(super) fn query(count: usize, login: bool) -> String {
    let aliases: String = (0..count)
        .map(|index| {
            format!(" r{index}: repository(owner: $o{index}, name: $n{index}) {{ ...Card }}")
        })
        .collect();
    let mut variables: Vec<String> = (0..count)
        .map(|index| format!("$o{index}: String!, $n{index}: String!"))
        .collect();
    if login {
        variables.push("$login: String!".into());
    }
    let parameters = if variables.is_empty() {
        String::new()
    } else {
        format!("({})", variables.join(", "))
    };
    let fragment = if login {
        FRAGMENT.to_owned() + ASSIGNED
    } else {
        FRAGMENT.to_owned()
    };
    format!("query Bar{parameters} {{ viewer {{ login }}{aliases} }} {fragment} }}")
}

pub(super) fn variables(names: &[String], login: Option<&str>) -> Value {
    let mut map = serde_json::Map::new();
    for (index, name) in names.iter().enumerate() {
        let (owner, repository) = name.split_once('/').unwrap_or((name, ""));
        map.insert(format!("o{index}"), owner.into());
        map.insert(format!("n{index}"), repository.into());
    }
    if let Some(login) = login {
        map.insert("login".into(), login.into());
    }
    Value::Object(map)
}

fn count(value: &Value) -> u64 {
    value["totalCount"].as_u64().unwrap_or(0)
}

fn more(value: &Value) -> bool {
    value["pageInfo"]["hasNextPage"].as_bool() == Some(true)
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn failed_suites(commit: &Value) -> Vec<&Value> {
    let ended = |conclusions: &[&str]| -> Vec<&Value> {
        commit["checkSuites"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|suite| {
                !suite["workflowRun"].is_null()
                    && suite["conclusion"]
                        .as_str()
                        .is_some_and(|conclusion| conclusions.contains(&conclusion))
            })
            .collect()
    };
    let failed = ended(&["FAILURE", "TIMED_OUT", "STARTUP_FAILURE"]);
    if failed.is_empty() {
        ended(&["CANCELLED"])
    } else {
        failed
    }
}

fn failed_context(context: &Value) -> bool {
    matches!(
        context["conclusion"].as_str().or(context["state"].as_str()),
        Some("FAILURE" | "ERROR" | "TIMED_OUT" | "STARTUP_FAILURE" | "CANCELLED")
    )
}

fn failed_at(commit: &Value) -> Option<i64> {
    let contexts = &commit["statusCheckRollup"]["contexts"];
    contexts["nodes"]
        .as_array()?
        .iter()
        .filter(|context| failed_context(context))
        .filter_map(|context| {
            timestamp(&context["completedAt"]).or_else(|| timestamp(&context["createdAt"]))
        })
        .min()
        .or_else(|| {
            more(contexts).then(|| {
                failed_suites(commit)
                    .into_iter()
                    .filter_map(|suite| timestamp(&suite["updatedAt"]))
                    .min()
            })?
        })
}

fn workflow(run: &Value) -> Option<Failing> {
    Some(Failing {
        name: Some(text(&run["workflow"]["name"])?),
        url: text(&run["url"]),
    })
}

fn failing(head: &Value) -> Option<Failing> {
    let contexts = &head["statusCheckRollup"]["contexts"];
    let failed: Vec<&Value> = contexts["nodes"]
        .as_array()?
        .iter()
        .filter(|context| failed_context(context))
        .collect();
    if failed.is_empty() && more(contexts) {
        return failed_suites(head)
            .into_iter()
            .find_map(|suite| workflow(&suite["workflowRun"]));
    }
    failed
        .iter()
        .find_map(|context| workflow(&context["checkSuite"]["workflowRun"]))
        .or_else(|| {
            failed.first().map(|context| Failing {
                name: text(&context["name"]).or_else(|| text(&context["context"])),
                url: [&context["url"], &context["targetUrl"], &head["url"]]
                    .into_iter()
                    .filter_map(text)
                    .find(|url| safe_link(url)),
            })
        })
}

/// Whether a workflow run for the commit is queued or running. GitHub leaves the
/// status rollup empty until a run's first job starts, and keeps a failed job's
/// colour while the rest of the run goes on, so the rollup alone misses both. A
/// suite without a run belongs to an app that may never report, and a run
/// waiting for someone to approve a deployment is not building.
fn building(commit: &Value) -> bool {
    commit["checkSuites"]["nodes"]
        .as_array()
        .is_some_and(|suites| {
            suites.iter().any(|suite| {
                !suite["workflowRun"].is_null()
                    && matches!(
                        suite["status"].as_str(),
                        Some("QUEUED" | "IN_PROGRESS" | "PENDING" | "REQUESTED")
                    )
            })
        })
}

fn broken(history: &[Value]) -> (Option<i64>, bool) {
    let run: Vec<&Value> = history
        .iter()
        .take_while(|commit| check(&commit["statusCheckRollup"]["state"]) == Some(Check::Failed))
        .collect();
    let Some(oldest) = run.last() else {
        return (None, false);
    };
    (failed_at(oldest), run.len() >= HISTORY)
}

fn pull(node: &Value) -> Option<PullRequest> {
    Some(PullRequest {
        number: node["number"].as_u64()?,
        url: text(&node["url"])?,
        draft: node["isDraft"].as_bool() == Some(true),
        check: check(&node["statusCheckRollup"]["state"]),
    })
}

pub(super) fn card(repository: &Value, login: Option<&str>) -> Option<Card> {
    let name = text(&repository["nameWithOwner"])?;
    let branch = &repository["defaultBranchRef"];
    let history: Vec<Value> = branch["target"]["history"]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let (broken_since, broken_at_least) = broken(&history);
    let pulls = &repository["pullRequests"];
    let nodes = pulls["nodes"].as_array().cloned().unwrap_or_default();
    let mut reviews = Vec::new();
    let mut yours = Vec::new();
    let mut partial = more(pulls) || nodes.len() > PULL_REQUESTS;
    let mut drafts = 0;
    for node in &nodes {
        let Some(pr) = pull(node) else { continue };
        drafts += u64::from(pr.draft);
        let requests = &node["reviewRequests"];
        partial |= more(requests)
            || requests["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.len() > REVIEWERS);
        let asked = login.is_some_and(|login| {
            requests["nodes"].as_array().is_some_and(|nodes| {
                nodes.iter().any(|request| {
                    request["requestedReviewer"]["login"]
                        .as_str()
                        .is_some_and(|reviewer| reviewer.eq_ignore_ascii_case(login))
                })
            })
        });
        if asked {
            reviews.push(pr.clone());
        }
        if node["viewerDidAuthor"].as_bool() == Some(true) {
            yours.push(pr);
        }
    }
    let assigned = repository
        .get("mine")
        .filter(|mine| !mine.is_null())
        .map(count);
    Some(Card {
        url: text(&repository["url"]).unwrap_or_else(|| format!("https://github.com/{name}")),
        name,
        pushed_at: timestamp(&repository["pushedAt"]),
        branch: text(&branch["name"]),
        commits: history
            .iter()
            .rev()
            .filter_map(|commit| {
                Some(Commit {
                    oid: text(&commit["oid"])?,
                    url: text(&commit["url"])?,
                    check: match check(&commit["statusCheckRollup"]["state"]) {
                        Some(Check::Failed) => Some(Check::Failed),
                        _ if building(commit) => Some(Check::Running),
                        check => check,
                    },
                })
            })
            .collect(),
        building: history.iter().any(building),
        broken_since,
        broken_at_least,
        failing: history.first().and_then(|head| {
            (check(&head["statusCheckRollup"]["state"]) == Some(Check::Failed))
                .then(|| failing(head))
                .flatten()
        }),
        pull_requests: count(pulls),
        drafts,
        reviews,
        yours,
        partial,
        issues: count(&repository["issues"]),
        assigned,
    })
}

pub(super) fn entries(data: &Value, names: &[String], login: Option<&str>) -> Vec<Entry> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| Entry {
            name: name.clone(),
            card: card(&data[format!("r{index}")], login),
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    pub(in crate::bar::github) fn commit(oid: &str, state: Option<&str>, contexts: Value) -> Value {
        json!({
            "oid": oid,
            "url": format!("https://github.com/o/r/commit/{oid}"),
            "statusCheckRollup": state.map(|state| json!({"state": state, "contexts": contexts}))
        })
    }

    pub(in crate::bar::github) fn repository(history: Vec<Value>, pulls: Value) -> Value {
        json!({
            "nameWithOwner": "kerwincarpede/nimble",
            "url": "https://github.com/kerwincarpede/nimble",
            "pushedAt": "2026-12-16T10:00:00Z",
            "defaultBranchRef": {"name": "main", "target": {"history": {"nodes": history}}},
            "pullRequests": pulls,
            "issues": {"totalCount": 24},
            "mine": {"totalCount": 3}
        })
    }

    fn failed_run(at: &str) -> Value {
        json!({"pageInfo": {"hasNextPage": false}, "nodes": [{
            "name": "build", "conclusion": "FAILURE", "completedAt": at,
            "url": "https://github.com/o/r/runs/1",
            "checkSuite": {"workflowRun": {"url": "https://github.com/o/r/actions/runs/9",
                                           "workflow": {"name": "Main build"}}}
        }]})
    }

    fn pulls() -> Value {
        json!({"totalCount": 6, "pageInfo": {"hasNextPage": false}, "nodes": [
            {"number": 418, "url": "https://github.com/o/r/pull/418", "isDraft": false, "viewerDidAuthor": false,
             "statusCheckRollup": {"state": "SUCCESS"},
             "reviewRequests": {"pageInfo": {"hasNextPage": false},
                                "nodes": [{"requestedReviewer": {"login": "KerwinCarpede"}}]}},
            {"number": 417, "url": "https://github.com/o/r/pull/417", "isDraft": false, "viewerDidAuthor": false,
             "statusCheckRollup": null,
             "reviewRequests": {"pageInfo": {"hasNextPage": false},
                                "nodes": [{"requestedReviewer": {"name": "a-team"}}]}},
            {"number": 411, "url": "https://github.com/o/r/pull/411", "isDraft": true, "viewerDidAuthor": true,
             "statusCheckRollup": {"state": "ERROR"},
             "reviewRequests": {"pageInfo": {"hasNextPage": false}, "nodes": []}}
        ]})
    }

    #[test]
    fn the_query_asks_for_every_repository_once_and_the_login_only_when_known() {
        let names = vec![
            "kerwincarpede/nimble".to_owned(),
            "northwind/relay".to_owned(),
        ];
        let with = query(2, true);
        assert!(with.contains("r0: repository(owner: $o0, name: $n0)"));
        assert!(with.contains("r1: repository(owner: $o1, name: $n1)"));
        assert!(with.contains("filterBy: {assignee: $login}"));
        assert!(with.starts_with(
            "query Bar($o0: String!, $n0: String!, $o1: String!, $n1: String!, $login: String!)"
        ));
        assert!(!query(2, false).contains("$login"));
        assert_eq!(with.matches('{').count(), with.matches('}').count());
        assert_eq!(
            variables(&names, Some("kerwincarpede")),
            json!({"o0": "kerwincarpede", "n0": "nimble", "o1": "northwind", "n1": "relay",
                   "login": "kerwincarpede"})
        );
    }

    #[test]
    fn reads_a_broken_build_reviews_and_failing_pull_requests() {
        let history = vec![
            commit("c9", Some("FAILURE"), failed_run("2026-12-16T09:00:00Z")),
            commit("c8", Some("ERROR"), failed_run("2026-12-16T08:00:00Z")),
            commit("c7", Some("SUCCESS"), json!({"nodes": []})),
            commit("c6", None, json!(null)),
            commit("c5", Some("PENDING"), json!({"nodes": []})),
        ];
        let card = card(&repository(history, pulls()), Some("kerwincarpede")).unwrap();
        assert_eq!(card.branch.as_deref(), Some("main"));
        assert_eq!(
            card.commits
                .iter()
                .map(|commit| commit.check)
                .collect::<Vec<_>>(),
            [
                Some(Check::Running),
                None,
                Some(Check::Passed),
                Some(Check::Failed),
                Some(Check::Failed)
            ],
            "oldest first"
        );
        assert_eq!(card.broken_since, timestamp(&json!("2026-12-16T08:00:00Z")));
        assert!(!card.broken_at_least);
        assert_eq!(
            card.failing,
            Some(Failing {
                name: Some("Main build".into()),
                url: Some("https://github.com/o/r/actions/runs/9".into())
            })
        );
        assert_eq!((card.pull_requests, card.drafts), (6, 1));
        assert_eq!(
            card.reviews.iter().map(|pr| pr.number).collect::<Vec<_>>(),
            [418],
            "direct requests only"
        );
        assert_eq!(card.yours.len(), 1);
        assert_eq!(card.yours[0].check, Some(Check::Failed));
        assert!(card.yours[0].draft);
        assert_eq!(
            (card.issues, card.assigned, card.partial),
            (24, Some(3), false)
        );
    }

    fn suites(states: &[(&str, bool)]) -> Value {
        let nodes: Vec<Value> = states
            .iter()
            .map(|&(status, run)| {
                json!({"status": status, "workflowRun": run.then(|| json!({"databaseId": 1}))})
            })
            .collect();
        json!({"nodes": nodes})
    }

    #[test]
    fn a_queued_or_running_workflow_marks_the_branch_building() {
        let mut queued = commit("c3", None, json!(null));
        queued["checkSuites"] = suites(&[("QUEUED", false), ("PENDING", true)]);
        let mut failing = commit("c2", Some("FAILURE"), failed_run("2026-12-16T09:00:00Z"));
        failing["checkSuites"] = suites(&[("IN_PROGRESS", true), ("COMPLETED", true)]);
        let building = card(
            &repository(vec![queued, failing], json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert_eq!(
            building
                .commits
                .iter()
                .map(|commit| commit.check)
                .collect::<Vec<_>>(),
            [Some(Check::Failed), Some(Check::Running)],
            "a waiting run counts before its jobs start; a failed job keeps its colour"
        );
        assert!(building.building);

        let mut idle = commit("c1", None, json!(null));
        idle["checkSuites"] = suites(&[("QUEUED", false), ("WAITING", true), ("COMPLETED", true)]);
        let idle = card(
            &repository(vec![idle], json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert_eq!(
            idle.commits[0].check, None,
            "an app suite without a run, or a run waiting for approval, is not a build"
        );
        assert!(!idle.building);
    }

    #[test]
    fn ten_failing_commits_say_at_least_and_a_status_context_names_the_failure() {
        let status = json!({"pageInfo": {"hasNextPage": false}, "nodes": [{
            "context": "ci/jenkins", "state": "FAILURE", "createdAt": "2026-12-16T07:00:00Z",
            "targetUrl": "https://ci.example.com/1"}]});
        let history = (0..10)
            .map(|index| commit(&format!("c{index}"), Some("FAILURE"), status.clone()))
            .collect();
        let card = card(
            &repository(history, json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert!(card.broken_at_least);
        assert_eq!(card.failing.unwrap().name.as_deref(), Some("ci/jenkins"));
        assert!(card.reviews.is_empty(), "no login, no reviews");
    }

    #[test]
    fn a_failure_past_the_first_checks_comes_from_its_workflow_run() {
        let passed = json!({"pageInfo": {"hasNextPage": true}, "nodes": [{
            "name": "lint", "conclusion": "SUCCESS", "completedAt": "2026-12-16T06:00:00Z"}]});
        let suite = |conclusion: &str, at: &str, name: &str| {
            json!({"status": "COMPLETED", "conclusion": conclusion, "updatedAt": at,
                   "workflowRun": {"url": format!("https://github.com/o/r/actions/runs/{name}"),
                                   "workflow": {"name": name}}})
        };
        let mut head = commit("c1", Some("FAILURE"), passed);
        head["checkSuites"] = json!({"nodes": [
            {"status": "COMPLETED", "conclusion": "FAILURE", "updatedAt": "2026-12-16T05:00:00Z",
             "workflowRun": null},
            suite("SUCCESS", "2026-12-16T06:00:00Z", "docs"),
            suite("CANCELLED", "2026-12-16T06:30:00Z", "superseded"),
            suite("FAILURE", "2026-12-16T07:00:00Z", "desktop")
        ]});
        let card = card(
            &repository(vec![head], json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert_eq!(card.broken_since, timestamp(&json!("2026-12-16T07:00:00Z")));
        assert_eq!(
            card.failing,
            Some(Failing {
                name: Some("desktop".into()),
                url: Some("https://github.com/o/r/actions/runs/desktop".into())
            })
        );
    }

    #[test]
    fn a_failure_reported_from_outside_github_links_to_its_commit() {
        let status = json!({"pageInfo": {"hasNextPage": false}, "nodes": [{
            "context": "ci/jenkins", "state": "FAILURE", "createdAt": "2026-12-16T07:00:00Z",
            "targetUrl": "https://ci.example.com/1"}]});
        let head = commit("c1", Some("FAILURE"), status);
        let card = card(
            &repository(vec![head], json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert_eq!(
            card.failing,
            Some(Failing {
                name: Some("ci/jenkins".into()),
                url: Some("https://github.com/o/r/commit/c1".into())
            })
        );
    }

    #[test]
    fn a_pass_counts_as_running_while_another_workflow_waits() {
        let mut waiting = commit("c2", Some("SUCCESS"), json!({"nodes": []}));
        waiting["checkSuites"] = suites(&[("COMPLETED", true), ("PENDING", true)]);
        let mut done = commit("c1", Some("SUCCESS"), json!({"nodes": []}));
        done["checkSuites"] = suites(&[("COMPLETED", true)]);
        let card = card(
            &repository(vec![waiting, done], json!({"totalCount": 0, "nodes": []})),
            None,
        )
        .unwrap();
        assert_eq!(
            card.commits
                .iter()
                .map(|commit| commit.check)
                .collect::<Vec<_>>(),
            [Some(Check::Passed), Some(Check::Running)]
        );
        assert!(card.building);
    }

    #[test]
    fn truncated_pull_requests_or_reviewers_mark_the_card_partial() {
        let mut many = pulls();
        many["pageInfo"]["hasNextPage"] = json!(true);
        assert!(card(&repository(vec![], many), Some("me")).unwrap().partial);
        let mut reviewers = pulls();
        reviewers["nodes"][0]["reviewRequests"]["pageInfo"]["hasNextPage"] = json!(true);
        assert!(
            card(&repository(vec![], reviewers), Some("me"))
                .unwrap()
                .partial
        );
    }

    #[test]
    fn a_missing_repository_comes_back_empty_while_the_rest_load() {
        let data = json!({"viewer": {"login": "me"}, "r0": null,
                          "r1": repository(vec![], json!({"totalCount": 0, "nodes": []}))});
        let names = vec![
            "northwind/gone".to_owned(),
            "kerwincarpede/nimble".to_owned(),
        ];
        let entries = entries(&data, &names, Some("me"));
        assert_eq!(entries[0].card, None);
        assert_eq!(entries[1].card.as_ref().unwrap().issues, 24);
    }
}
