use crate::{Inbox, Manifest, Pairings};
use anyhow::{Result, ensure};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::SocketAddr,
    path::Path,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};
use tiny_http::{Header, Method, Request, Response, Server, SslConfig};

#[derive(Serialize, Deserialize)]
struct Identity {
    cert: String,
    key: String,
    fingerprint: String,
}

impl Identity {
    fn load(root: &Path) -> Result<Self> {
        std::fs::create_dir_all(root)?;
        let path = root.join("display-identity.json");
        match std::fs::read(&path) {
            Ok(bytes) => return Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let CertifiedKey { cert, key_pair } =
            generate_simple_self_signed(vec!["classroom-display.local".into()])?;
        let identity = Self {
            fingerprint: format!("{:x}", Sha256::digest(cert.der())),
            cert: cert.pem(),
            key: key_pair.serialize_pem(),
        };
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(&serde_json::to_vec(&identity)?)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(path)?;
        Ok(identity)
    }
}

pub struct Classroom {
    pub inbox: Inbox,
    pub pairings: Mutex<Pairings>,
    pub fingerprint: String,
    pub name: String,
    pub port: u16,
    pub received: AtomicU64,
}

impl Classroom {
    /// The listener belongs to this application. Dropping its last owner releases the port.
    pub fn start(root: &Path, address: SocketAddr, name: String) -> Result<Arc<Self>> {
        let identity = Identity::load(root)?;
        let inbox = Inbox::open(&root.join("received"), &identity.fingerprint)?;
        let server = Arc::new(
            Server::https(
                address,
                SslConfig {
                    certificate: identity.cert.into_bytes(),
                    private_key: identity.key.into_bytes(),
                },
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?,
        );
        let port = server.server_addr().to_ip().unwrap().port();
        let link = Arc::new(Self {
            inbox,
            pairings: Mutex::new(Pairings::default()),
            fingerprint: identity.fingerprint,
            name,
            port,
            received: AtomicU64::new(0),
        });
        for _ in 0..4 {
            let weak = Arc::downgrade(&link);
            let server = server.clone();
            thread::spawn(move || Self::serve(weak, server));
        }
        Ok(link)
    }

    fn serve(weak: Weak<Self>, server: Arc<Server>) {
        while weak.strong_count() > 0 {
            let req = match server.recv_timeout(Duration::from_millis(400)) {
                Ok(Some(req)) => req,
                Ok(None) => continue,
                Err(_) => break,
            };
            let Some(link) = weak.upgrade() else {
                break;
            };
            let mut req = req;
            let result = link.route(&mut req);
            let (status, body) = match result {
                Ok(v) => (200, v),
                Err((status, msg)) => (status, json!({"error":msg})),
            };
            let _ = req.respond(
                Response::from_string(body.to_string())
                    .with_status_code(status)
                    .with_header(
                        Header::from_bytes("Content-Type", "application/json; charset=utf-8")
                            .unwrap(),
                    )
                    .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
            );
        }
    }

    fn route(&self, req: &mut Request) -> Result<Value, (u16, String)> {
        let method = req.method().clone();
        let route = req.url().to_owned();
        let error = |code, msg: &str| (code, msg.to_string());
        if method == Method::Get && route == "/lan/v1/display" {
            return Ok(json!({"deviceId":self.fingerprint,"screenName":self.name}));
        }
        if method == Method::Post && route == "/lan/v1/pairings" {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase", deny_unknown_fields)]
            struct Pair {
                code: String,
                device_name: String,
            }
            let pair: Pair = read_json(req).map_err(|_| error(400, "配对请求无效"))?;
            let rx = self
                .pairings
                .lock()
                .unwrap()
                .request(&pair.device_name, &pair.code)
                .map_err(|e| error(403, &e.to_string()))?;
            let grant = rx
                .recv_timeout(Duration::from_secs(60))
                .ok()
                .flatten()
                .ok_or_else(|| error(403, "大屏未确认配对，请重试"))?;
            return Ok(
                json!({"deviceId":self.fingerprint,"screenName":self.name,"token":grant.token,"expiresInSecs":grant.expires_in_secs}),
            );
        }
        let bearer = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
            .unwrap_or_default();
        let (sender, name) = self
            .pairings
            .lock()
            .unwrap()
            .sender(bearer)
            .ok_or_else(|| error(401, "请重新配对大屏"))?;
        if method == Method::Post && route == "/lan/v1/transfers" {
            let manifest: Manifest = read_json(req).map_err(|_| error(400, "资料清单无效"))?;
            return self
                .inbox
                .create(&sender, &name, &manifest)
                .map(|v| json!(v))
                .map_err(|e| error(409, &e.to_string()));
        }
        let rest = route
            .strip_prefix("/lan/v1/transfers/")
            .ok_or_else(|| error(404, "未知请求"))?;
        if method == Method::Get {
            return self
                .inbox
                .status(&sender, rest)
                .map(|v| json!(v))
                .map_err(|_| error(404, "找不到发送记录"));
        }
        if method == Method::Put
            && let Some(id) = rest.strip_suffix("/content")
        {
            let status = self
                .inbox
                .status(&sender, id)
                .map_err(|_| error(404, "找不到发送记录"))?;
            let receipt = self
                .inbox
                .upload(&sender, id, req.as_reader())
                .map_err(|e| error(422, &e.to_string()))?;
            if status.state != "saved" {
                self.received.fetch_add(1, Ordering::Relaxed);
            }
            return Ok(json!(receipt));
        }
        Err(error(404, "未知请求"))
    }
}

fn read_json<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    let mut buf = vec![];
    req.as_reader().take(8193).read_to_end(&mut buf)?;
    ensure!(buf.len() <= 8192, "请求过大");
    Ok(serde_json::from_slice(&buf)?)
}
