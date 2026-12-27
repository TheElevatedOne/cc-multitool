//! The plan of the Claude account, and whether usage credits are switched on. Nothing else of the account is read.

use crate::{files, paths::Paths};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// `max`, `pro`, `free` ..., when Claude Code knows it.
    pub plan: Option<String>,
    /// Work can go on with usage credits when a limit is reached.
    pub credits: bool,
}

/// What an entry has to know before it goes on without a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    /// It uses up the limits faster.
    Plan,
    /// It goes on without credits.
    Credits,
}

impl Doubt {
    pub fn parse(text: &str) -> Option<Doubt> {
        match text {
            "plan" => Some(Doubt::Plan),
            "credits" => Some(Doubt::Credits),
            _ => None,
        }
    }
}

impl Account {
    pub fn load(paths: &Paths) -> Account {
        let read = |path: &std::path::Path| -> Value {
            files::read(path)
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default()
        };
        let account = &read(&paths.claude_json)["oauthAccount"];
        // The login keeps the plan it was made with, so it is only asked when nothing newer is there.
        let plan = account["organizationType"].as_str().map_or_else(
            || {
                let login = read(&paths.claude.join(".credentials.json"));
                login["claudeAiOauth"]["subscriptionType"]
                    .as_str()
                    .map(str::to_string)
            },
            |plan| Some(plan.trim_start_matches("claude_").to_string()),
        );
        Account {
            plan: plan.filter(|p| !p.is_empty()),
            credits: account["hasExtraUsageEnabled"] == true,
        }
    }

    /// Whether to ask before something with this doubt goes on.
    pub fn asks(&self, doubt: Doubt) -> bool {
        match doubt {
            Doubt::Plan => matches!(self.plan.as_deref(), None | Some("pro" | "free")),
            Doubt::Credits => self.credits,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;
    use serde_json::json;

    #[test]
    fn small_and_unknown_plans_ask() {
        let dir = Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        let of = |account: Value| {
            let text = json!({"oauthAccount": account, "projects": {}}).to_string();
            files::write(&paths.claude_json, text.as_bytes()).unwrap();
            Account::load(&paths)
        };
        for (plan, asks) in [
            ("claude_max", false),
            ("claude_ultra", false),
            ("claude_team", false),
            ("claude_enterprise", false),
            ("claude_pro", true),
            ("claude_free", true),
        ] {
            let account = of(json!({"organizationType": plan}));
            assert_eq!(account.asks(Doubt::Plan), asks, "{plan}");
            assert!(!account.asks(Doubt::Credits));
        }
        assert!(of(json!({"hasExtraUsageEnabled": true})).asks(Doubt::Credits));
        assert!(!of(json!({"hasExtraUsageEnabled": null})).asks(Doubt::Credits));
        assert!(of(json!(null)).asks(Doubt::Plan));
    }

    #[test]
    fn the_login_says_the_plan_when_nothing_else_does() {
        let dir = Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        assert_eq!(Account::load(&paths), Account::default());
        let login = json!({"claudeAiOauth": {"subscriptionType": "max", "accessToken": "x"}});
        let file = paths.claude.join(".credentials.json");
        files::write(&file, login.to_string().as_bytes()).unwrap();
        assert_eq!(Account::load(&paths).plan.as_deref(), Some("max"));
        // What Claude Code has asked the server for is newer than the login.
        let account = json!({"oauthAccount": {"organizationType": "claude_pro"}});
        files::write(&paths.claude_json, account.to_string().as_bytes()).unwrap();
        assert_eq!(Account::load(&paths).plan.as_deref(), Some("pro"));
    }
}
