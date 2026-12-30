use crate::config::Agents;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maker {
    #[default]
    T3,
    Copilot,
    OpenCode,
}
impl Maker {
    pub const ALL: [Maker; 3] = [Maker::T3, Maker::Copilot, Maker::OpenCode];
    pub fn name(self) -> &'static str {
        self.apps()[0]
    }
    pub fn apps(self) -> &'static [&'static str] {
        match self {
            Maker::T3 => &["T3 Code"],
            Maker::Copilot => &["GitHub Copilot"],
            Maker::OpenCode => &["OpenCode", "OpenChamber"],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub project: String,
    pub parent: String,
    pub run: String,
    pub status: String,
    pub queued: bool,
    pub request: String,
    pub background: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Working,
    Question,
    Approval,
    Done,
    Failed,
}
impl Phase {
    pub fn waits(self) -> bool {
        matches!(self, Phase::Question | Phase::Approval)
    }
    pub fn wanted(self, by: Agents) -> bool {
        match by {
            Agents::Off => false,
            Agents::Needed => self.waits() || self == Phase::Failed,
            Agents::All => self.waits() || matches!(self, Phase::Failed | Phase::Done),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub project: String,
    pub run: String,
    pub phase: Phase,
    pub by: Maker,
    pub within: Vec<u32>,
}

fn phase(r: &Row) -> Phase {
    match r.request.as_str() {
        "user_input" => return Phase::Question,
        "" | "auth_refresh" => {}
        _ => return Phase::Approval,
    }
    let tasks = serde_json::from_str::<Value>(&r.background).ok();
    let tasks = tasks.as_ref().and_then(Value::as_array).map_or(&[][..], |a| a);
    let is = |t: &Value, k: &str| t[k].as_bool() == Some(true);
    if tasks.iter().any(|t| is(t, "needsUserAction")) {
        return Phase::Question;
    }
    let more = r.queued || tasks.iter().any(|t| is(t, "awaited") || matches!(t["kind"].as_str(), Some("subagent" | "background_task")));
    match r.status.as_str() {
        "preparing" | "starting" | "running" | "waiting" => Phase::Working,
        "completed" if more => Phase::Working,
        "completed" => Phase::Done,
        "failed" => Phase::Failed,
        _ => Phase::Idle,
    }
}

pub fn agents(rows: &[Row], by: Maker) -> Vec<Agent> {
    let agent = |r: &Row| Agent { id: r.id.clone(), title: r.title.trim().into(), project: r.project.clone(), run: r.run.clone(), phase: phase(r), by, within: vec![] };
    let mut out: Vec<Agent> = rows.iter().filter(|r| r.parent.is_empty()).map(agent).collect();
    for r in rows.iter().filter(|r| !r.parent.is_empty()) {
        let asks = phase(r);
        if !asks.waits() {
            continue;
        }
        let mut top = r;
        for _ in 0..rows.len() {
            match rows.iter().find(|p| p.id == top.parent) {
                Some(p) => top = p,
                None => break,
            }
        }
        if let Some(a) = out.iter_mut().find(|a| a.id == top.id && a.phase == Phase::Working) {
            a.phase = asks;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wsl {
    pub distro: Option<String>,
    pub only: bool,
}
pub fn wsl(settings: &str) -> Option<Wsl> {
    let v: Value = serde_json::from_str(settings).ok()?;
    let on = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
    let distro = v.get("wslDistro").and_then(Value::as_str).filter(|d| !d.is_empty()).map(String::from);
    on("wslBackendEnabled").then(|| Wsl { distro, only: on("wslOnly") })
}

pub fn news<'a>(was: &[Agent], now: &'a [Agent]) -> Vec<&'a Agent> {
    now.iter()
        .filter(|a| {
            let before = was.iter().find(|b| b.id == a.id);
            match a.phase {
                Phase::Idle | Phase::Working => false,
                Phase::Question | Phase::Approval => before.is_none_or(|b| b.phase != a.phase),
                Phase::Done | Phase::Failed => before.is_some_and(|b| b.run != a.run || b.phase == Phase::Working || b.phase.waits()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, status: &str) -> Row {
        Row { id: id.into(), title: format!("{id} "), run: "1".into(), status: status.into(), ..Default::default() }
    }
    fn one(r: Row) -> Phase {
        agents(&[r], Maker::T3)[0].phase
    }
    #[test]
    fn each_state_has_its_meaning() {
        for (s, p) in [("running", Phase::Working), ("waiting", Phase::Working), ("completed", Phase::Done), ("failed", Phase::Failed), ("interrupted", Phase::Idle), ("", Phase::Idle)] {
            assert_eq!(one(row("a", s)), p, "{s}");
        }
        assert_eq!(one(Row { request: "user_input".into(), ..row("a", "running") }), Phase::Question);
        assert_eq!(one(Row { request: "command".into(), ..row("a", "running") }), Phase::Approval);
        assert_eq!(one(Row { request: "auth_refresh".into(), ..row("a", "running") }), Phase::Working);
    }
    #[test]
    fn it_is_not_done_while_something_goes_on() {
        let with = |b: &str| one(Row { background: b.into(), ..row("a", "completed") });
        assert_eq!(one(Row { queued: true, ..row("a", "completed") }), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"subagent"}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","awaited":true}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","needsUserAction":true}]"#), Phase::Question);
        for quiet in [r#"[{"taskId":"x","kind":"command"}]"#, "[]", "null", "", "{", r#"{"kind":"subagent"}"#] {
            assert_eq!(with(quiet), Phase::Done, "{quiet}");
        }
    }
    #[test]
    fn a_helper_speaks_through_its_thread() {
        let asks = Row { parent: "b".into(), request: "command".into(), ..row("c", "running") };
        let v = agents(&[row("a", "running"), Row { parent: "a".into(), ..row("b", "running") }, asks.clone()], Maker::T3);
        assert_eq!((v.len(), v[0].phase, v[0].title.as_str()), (1, Phase::Approval, "a"));
        assert!(agents(&[Row { parent: "c".into(), ..row("b", "running") }, asks], Maker::T3).is_empty());
    }
    #[test]
    fn it_can_work_in_a_distribution() {
        let of = |distro: Option<&str>, only| Some(Wsl { distro: distro.map(String::from), only });
        assert_eq!(wsl(r#"{"wslBackendEnabled":true,"wslDistro":"Ubuntu","wslOnly":true}"#), of(Some("Ubuntu"), true));
        assert_eq!(wsl(r#"{"wslBackendEnabled":true,"wslDistro":null}"#), of(None, false));
        for off in [r#"{"wslBackendEnabled":false,"wslDistro":"Ubuntu","wslOnly":true}"#, r#"{"wslOnly":true}"#, "{}", "[]", "", r#"{"wslBackendEnabled":"true"}"#] {
            assert_eq!(wsl(off), None, "{off}");
        }
    }
    #[test]
    fn only_changes_are_news() {
        let v = |s: &str, run: &str| agents(&[Row { run: run.into(), ..row("a", s) }], Maker::T3);
        let phases = |was: &[Agent], now: &[Agent]| news(was, now).iter().map(|a| a.phase).collect::<Vec<_>>();
        assert_eq!(phases(&v("running", "1"), &v("completed", "1")), [Phase::Done]);
        assert_eq!(phases(&v("completed", "1"), &v("completed", "2")), [Phase::Done], "it was over before the next look");
        assert_eq!(phases(&v("completed", "1"), &v("completed", "1")), []);
        assert_eq!(phases(&[], &v("completed", "1")), []);
        assert_eq!(phases(&v("running", "1"), &v("interrupted", "1")), []);
        let asks = agents(&[Row { request: "user_input".into(), ..row("a", "running") }], Maker::T3);
        assert_eq!(phases(&v("running", "1"), &asks), [Phase::Question]);
        assert_eq!(phases(&[], &asks), [Phase::Question], "it began and asked between two looks");
        assert_eq!(phases(&asks, &asks), []);
        assert!(!Phase::Done.wanted(Agents::Needed) && Phase::Done.wanted(Agents::All) && !Phase::Question.wanted(Agents::Off));
    }
}
