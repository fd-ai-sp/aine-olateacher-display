use anyhow::{Result, ensure};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grant {
    pub token: String,
    pub expires_in_secs: u64,
}

struct Pending {
    name: String,
    until: Instant,
    reply: Sender<Option<Grant>>,
}

#[derive(Default)]
pub struct Pairings {
    challenge: Option<(String, Instant, u8)>,
    pending: Option<Pending>,
    sessions: HashMap<String, (String, String, Instant)>,
}

impl Pairings {
    /// Rotate the one-time screen code explicitly. An unanswered request never grants access.
    pub fn issue_code(&mut self) -> String {
        let code = format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000);
        self.challenge = Some((code.clone(), Instant::now() + Duration::from_secs(120), 0));
        code
    }

    pub fn request(&mut self, name: &str, code: &str) -> Result<Receiver<Option<Grant>>> {
        ensure!(
            !name.trim().is_empty() && name.len() <= 120 && !name.chars().any(char::is_control),
            "电脑名称无效"
        );
        let (expected, until, tries) = self
            .challenge
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("请在大屏上获取新配对码"))?;
        *tries = tries.saturating_add(1);
        ensure!(
            *tries <= 6 && Instant::now() < *until && expected == code,
            "配对码无效或已过期"
        );
        self.challenge = None;
        let (reply, rx) = mpsc::channel();
        self.pending = Some(Pending {
            name: name.into(),
            until: Instant::now() + Duration::from_secs(60),
            reply,
        });
        Ok(rx)
    }

    pub fn pending_name(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .filter(|p| p.until > Instant::now())
            .map(|p| p.name.as_str())
    }

    pub fn decide(&mut self, allow: bool) {
        let Some(p) = self.pending.take() else {
            return;
        };
        let now = Instant::now();
        self.sessions.retain(|_, (_, _, until)| *until > now);
        if allow && now < p.until {
            let grant = Grant {
                token: Uuid::new_v4().simple().to_string(),
                expires_in_secs: 8 * 3600,
            };
            if p.reply.send(Some(grant.clone())).is_ok() {
                self.sessions.insert(
                    grant.token,
                    (
                        Uuid::new_v4().to_string(),
                        p.name,
                        now + Duration::from_secs(grant.expires_in_secs),
                    ),
                );
            }
        } else {
            let _ = p.reply.send(None);
        }
    }

    pub fn sender(&self, token: &str) -> Option<(String, String)> {
        self.sessions
            .get(token)
            .filter(|(_, _, until)| *until > Instant::now())
            .map(|(id, name, _)| (id.clone(), name.clone()))
    }
}
