use anyhow::{Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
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

#[derive(Clone, Serialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
}
struct Pending {
    request: Peer,
    source: Peer,
    until: Instant,
    reply: Sender<Option<Grant>>,
}
struct Session {
    source: Peer,
    expires: Instant,
    seen: Instant,
}

#[derive(Default)]
pub struct Pairings {
    challenge: Option<(String, Instant, u8)>,
    invitation: Option<(String, Instant)>,
    pending: Vec<Pending>,
    sessions: HashMap<String, Session>,
}

impl Pairings {
    pub fn issue_code(&mut self) -> String {
        let code = format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000);
        self.challenge = Some((code.clone(), Instant::now() + Duration::from_secs(120), 0));
        code
    }

    /// The QR can be scanned by several teachers. Each PC still needs its own screen approval.
    pub fn invite(&mut self) -> String {
        let now = Instant::now();
        if let Some((value, until)) = &self.invitation
            && *until > now
        {
            return value.clone();
        }
        let value = Uuid::new_v4().simple().to_string();
        self.invitation = Some((value.clone(), now + Duration::from_secs(300)));
        value
    }

    pub fn request_invite(
        &mut self,
        device: &str,
        teacher: &str,
        key: Option<&str>,
        invite: &str,
    ) -> Result<Receiver<Option<Grant>>> {
        ensure!(
            self.invitation
                .as_ref()
                .is_some_and(|(v, end)| v == invite && *end > Instant::now()),
            "二维码已过期，请重新扫码"
        );
        self.enqueue(device, teacher, key)
    }

    pub fn request(&mut self, device: &str, code: &str) -> Result<Receiver<Option<Grant>>> {
        self.request_code(device, "", None, code)
    }

    pub fn request_code(
        &mut self,
        device: &str,
        teacher: &str,
        key: Option<&str>,
        code: &str,
    ) -> Result<Receiver<Option<Grant>>> {
        let (expected, until, tries) = self
            .challenge
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("请在大屏上获取新配对码"))?;
        *tries = tries.saturating_add(1);
        ensure!(
            *tries <= 6 && Instant::now() < *until && expected == code,
            "配对码无效或已过期"
        );
        let waiting = self.enqueue(device, teacher, key)?;
        self.challenge = None;
        Ok(waiting)
    }

    fn enqueue(
        &mut self,
        device: &str,
        teacher: &str,
        key: Option<&str>,
    ) -> Result<Receiver<Option<Grant>>> {
        let valid =
            |s: &str| s.len() <= 120 && !s.chars().any(char::is_control) && !s.contains(" · ");
        ensure!(
            !device.trim().is_empty() && valid(device) && valid(teacher),
            "电脑或教师名称无效"
        );
        let source_id = match key {
            Some(k) => {
                ensure!(
                    k.len() == 64 && k.bytes().all(|c| c.is_ascii_hexdigit()),
                    "电脑身份无效"
                );
                format!("{:x}", Sha256::digest(k.as_bytes()))
            }
            None => Uuid::new_v4().to_string(),
        };
        let now = Instant::now();
        self.pending.retain(|p| p.until > now);
        ensure!(
            self.pending.len() < 12 && !self.pending.iter().any(|p| p.source.id == source_id),
            "已有配对请求等待确认，请稍后再试"
        );
        let name = if teacher.trim().is_empty() {
            device.trim().to_owned()
        } else {
            format!("{} · {}", teacher.trim(), device.trim())
        };
        let (reply, rx) = mpsc::channel();
        self.pending.push(Pending {
            request: Peer {
                id: Uuid::new_v4().to_string(),
                name: name.clone(),
            },
            source: Peer {
                id: source_id,
                name,
            },
            until: now + Duration::from_secs(60),
            reply,
        });
        Ok(rx)
    }

    pub fn pending(&self) -> Vec<Peer> {
        let now = Instant::now();
        self.pending
            .iter()
            .filter(|p| p.until > now)
            .map(|p| p.request.clone())
            .collect()
    }

    pub fn decide_request(&mut self, id: &str, allow: bool) -> bool {
        let now = Instant::now();
        self.pending.retain(|p| p.until > now);
        let Some(index) = self.pending.iter().position(|p| p.request.id == id) else {
            return false;
        };
        let p = self.pending.remove(index);
        self.sessions.retain(|_, s| s.expires > now);
        if allow {
            let grant = Grant {
                token: Uuid::new_v4().simple().to_string(),
                expires_in_secs: 8 * 3600,
            };
            if p.reply.send(Some(grant.clone())).is_ok() {
                self.sessions.retain(|_, s| s.source.id != p.source.id);
                self.sessions.insert(
                    grant.token,
                    Session {
                        source: p.source,
                        seen: now,
                        expires: now + Duration::from_secs(grant.expires_in_secs),
                    },
                );
            }
        } else {
            let _ = p.reply.send(None);
        }
        true
    }

    /// Only authenticated traffic renews presence. The grant can outlive a temporary LAN outage.
    pub fn sender(&mut self, token: &str) -> Option<(String, String)> {
        let now = Instant::now();
        let s = self.sessions.get_mut(token).filter(|s| s.expires > now)?;
        s.seen = now;
        Some((s.source.id.clone(), s.source.name.clone()))
    }

    pub fn online(&self) -> Vec<Peer> {
        let now = Instant::now();
        let mut peers: Vec<_> = self
            .sessions
            .values()
            .filter(|s| s.expires > now && now.duration_since(s.seen) < Duration::from_secs(75))
            .map(|s| s.source.clone())
            .collect();
        peers.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        peers
    }

    pub fn disconnect(&mut self, token: &str) {
        self.sessions.remove(token);
    }
}
