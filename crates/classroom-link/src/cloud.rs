//! A classroom borrows one teacher's personal drive for the lifetime of its login.
//! Only the public verification link and display metadata cross into the WebView.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;
use uuid::Uuid;

const LOGIN: &str = "/api/coordination/v1/login";
const RESOURCE: &str = "/api/v1/cloud/resource/api/v1";
const METADATA_LIMIT: u64 = 8 << 20;
const FILE_LIMIT: u64 = 128 << 20;
const WHITEBOARD_FILE_LIMIT: usize = 64 << 20;
pub const PUBLIC_ORIGIN: &str = "https://olateacher.amdox.com.cn";

#[derive(Clone)]
struct Attempt {
    id: String,
    device: String,
    verifier: String,
    login_code: String,
    url: String,
    until: Instant,
    platform: Option<String>,
}

#[derive(Clone)]
struct Session {
    binding: String,
    token: String,
    owner: String,
    tenant: String,
    info: Value,
    until: Instant,
}

#[derive(Default)]
struct State {
    request: String,
    attempt: Option<Attempt>,
    session: Option<Session>,
}

pub struct DriveFile {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

pub struct CloudDrive {
    origin: Url,
    http: ureq::Agent,
    state: Mutex<State>,
}

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("云端响应缺少必要信息")
}

fn node_id(id: &str) -> bool {
    (1..=19).contains(&id.len()) && !id.starts_with('0') && id.bytes().all(|c| c.is_ascii_digit())
}

impl CloudDrive {
    pub fn production() -> Self {
        Self::new(PUBLIC_ORIGIN).expect("built-in cloud origin")
    }

    /// Tests use a literal loopback origin. The packaged entry point selects the product HTTPS site.
    pub fn new(origin: &str) -> Result<Self> {
        let url = Url::parse(origin)?;
        let local = url.host_str() == Some("127.0.0.1");
        ensure!(
            (url.scheme() == "https" || (local && url.scheme() == "http"))
                && url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none(),
            "云端地址无效"
        );
        let mut config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(45)))
            .max_redirects(0)
            .http_status_as_error(false);
        if local {
            config = config.proxy(None);
        }
        Ok(Self {
            origin: url,
            http: config.build().into(),
            state: Mutex::default(),
        })
    }

    fn fetch(
        &self,
        path: &str,
        data: Option<&Value>,
        token: Option<&str>,
        limit: u64,
    ) -> Result<Vec<u8>> {
        ensure!(
            path.starts_with('/') && !path.starts_with("//"),
            "云端请求路径无效"
        );
        let url = self.origin.join(path)?;
        ensure!(url.origin() == self.origin.origin(), "云端请求地址无效");
        let response = if let Some(body) = data {
            let mut request = self
                .http
                .post(url.as_str())
                .header("Content-Type", "application/json")
                .header("Origin", self.origin.origin().ascii_serialization())
                .header("Blade-Requested-With", "BladeHttpRequest");
            if let Some(t) = token {
                request = request.header("Authorization", format!("Bearer {t}"));
            }
            request.send(serde_json::to_vec(body)?)
        } else {
            let mut request = self
                .http
                .get(url.as_str())
                .header("Blade-Requested-With", "BladeHttpRequest");
            if let Some(t) = token {
                request = request.header("Authorization", format!("Bearer {t}"));
            }
            request.call()
        };
        self.response_bytes(response, token, limit)
    }

    fn response_bytes(
        &self,
        response: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
        token: Option<&str>,
        limit: u64,
    ) -> Result<Vec<u8>> {
        let mut res =
            response.map_err(|_| anyhow::anyhow!("无法连接欧拉云端，请检查网络后重试"))?;
        let status = res.status().as_u16();
        if status == 401
            && let Some(token) = token
        {
            let mut state = self.state.lock().unwrap();
            if state.session.as_ref().is_some_and(|s| s.token == token) {
                state.session = None;
            }
            bail!("登录已过期，请重新登录");
        }
        match status {
            200..=299 => (),
            401 | 403 => bail!("账号、密码或授权无效，请重新确认"),
            404 => bail!("云盘文件已移除或服务不可用"),
            409 | 410 => bail!("登录请求已失效，请刷新二维码"),
            429 => bail!("请求过于频繁，请稍后重试"),
            _ => bail!("云端请求失败（HTTP {status}）"),
        }
        res.body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|_| anyhow::anyhow!("云端内容过大或传输未完成"))
    }

    fn json(&self, path: &str, data: Option<&Value>, token: Option<&str>) -> Result<Value> {
        let raw = self.fetch(path, data, token, METADATA_LIMIT)?;
        Self::json_payload(&raw)
    }

    fn json_payload(raw: &[u8]) -> Result<Value> {
        let mut v: Value = serde_json::from_slice(raw).context("云端响应格式无效")?;
        ensure!(
            v["success"] != false
                && v["error"].is_null()
                && v["code"].as_i64().is_none_or(|n| n == 0 || n == 200),
            "云端未接受请求，请核对账号或重新登录"
        );
        Ok(if v.get("data").is_some() {
            v["data"].take()
        } else {
            v
        })
    }

    fn attempt(&self, id: &str) -> Result<Attempt> {
        self.state
            .lock()
            .unwrap()
            .attempt
            .as_ref()
            .filter(|a| a.id == id && a.until > Instant::now())
            .cloned()
            .context("登录请求已失效，请重新登录")
    }

    fn start(&self, id: &str) -> Result<Value> {
        ensure!(!id.is_empty() && id.len() <= 64, "登录请求无效");
        {
            let mut state = self.state.lock().unwrap();
            ensure!(
                state
                    .session
                    .as_ref()
                    .is_none_or(|s| s.until <= Instant::now()),
                "请先退出当前账号"
            );
            state.request = id.to_owned();
            state.attempt = None;
        }
        let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let raw = self.json(
            &format!("{LOGIN}/start"),
            Some(&json!({"codeChallenge":challenge})),
            None,
        )?;
        let device = field(&raw, "device_code")?.to_owned();
        let login_code = field(&raw, "user_code")?.to_owned();
        ensure!(
            login_code.len() <= 768
                && login_code
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
            "云端登录码无效"
        );
        let mut url = self.origin.join("/oauth/authorize")?;
        url.query_pairs_mut().append_pair("loginCode", &login_code);
        let ttl = raw["expires_in"].as_u64().unwrap_or(300).clamp(1, 600);
        let attempt = Attempt {
            id: id.to_owned(),
            device,
            verifier,
            login_code,
            url: url.to_string(),
            until: Instant::now() + Duration::from_secs(ttl),
            platform: None,
        };
        let (size, path) = crate::qr_path(url.as_str())?;
        let mut s = self.state.lock().unwrap();
        ensure!(s.request == id, "登录已取消");
        s.attempt = Some(attempt);
        Ok(
            json!({"requestId":id,"url":url.as_str(),"size":size,"path":path,"expiresIn":ttl,"interval":raw["interval"].as_u64().unwrap_or(2).clamp(1,15)}),
        )
    }

    fn poll(&self, id: &str) -> Result<Value> {
        let a = self.attempt(id)?;
        let reply = self.json(
            &format!("{LOGIN}/poll"),
            Some(&json!({"deviceCode":a.device})),
            None,
        )?;
        match reply["status"].as_str() {
            Some("pending" | "slow_down") => return Ok(json!({"status":reply["status"]})),
            Some("approved") => (),
            _ => bail!("登录请求已结束，请重新登录"),
        }
        self.attempt(id)?;
        let token = self.json(
            &format!("{LOGIN}/exchange"),
            Some(&json!({"deviceCode":a.device,"codeVerifier":a.verifier})),
            None,
        )?;
        let access = field(&token, "access_token")?.to_owned();
        let owner = field(&token, "user_id")?.to_owned();
        let tenant = field(&token, "tenant_id")?.to_owned();
        let label = ["real_name", "nick_name", "user_name", "account"]
            .iter()
            .find_map(|k| token[*k].as_str().filter(|v| !v.is_empty()))
            .unwrap_or("当前老师");
        let ttl = token["expires_in"].as_u64().unwrap_or(3600).clamp(1, 86400);
        let mut s = self.state.lock().unwrap();
        let live = s
            .attempt
            .as_ref()
            .filter(|live| live.id == id && live.until > Instant::now())
            .context("登录已取消")?;
        let binding = Uuid::new_v4().to_string();
        let info = json!({"binding":binding,"name":label,"username":token["account"].as_str().or(token["user_name"].as_str()).unwrap_or(""),"platform":live.platform.as_deref().or(token["tenant_name"].as_str()),"expiresIn":ttl});
        s.session = Some(Session {
            binding,
            token: access,
            owner,
            tenant,
            info: info.clone(),
            until: Instant::now() + Duration::from_secs(ttl),
        });
        s.attempt = None;
        Ok(json!({"status":"approved","account":info}))
    }

    fn session(&self, expected: Option<&str>) -> Result<Session> {
        let mut s = self.state.lock().unwrap();
        if s.session
            .as_ref()
            .is_some_and(|x| x.until <= Instant::now())
        {
            s.session = None;
        }
        s.session
            .as_ref()
            .filter(|x| expected.is_none_or(|e| e == x.binding))
            .cloned()
            .context("请先在课堂连接登录")
    }

    fn node(&self, raw: &Value, session: &Session) -> Result<Value> {
        let id = field(raw, "id")?;
        ensure!(
            node_id(id) && raw["ownerId"] == session.owner && raw["tenantId"] == session.tenant,
            "资料不属于当前老师"
        );
        let kind = field(raw, "nodeType")?;
        ensure!(
            matches!(kind, "folder" | "file" | "doc"),
            "不支持的资料类型"
        );
        Ok(
            json!({"id":id,"name":field(raw,"name")?,"nodeType":kind,"mime":raw["mimeType"],"updatedAt":raw["updatedAt"],"size":raw["fileSize"]}),
        )
    }

    fn list(&self, args: &Value) -> Result<Value> {
        let s = self.session(args["binding"].as_str())?;
        let parent = args["parentId"].as_str().unwrap_or("");
        ensure!(parent.is_empty() || node_id(parent), "文件夹无效");
        let v = self.json(
            &format!("{RESOURCE}/cloud-drive/nodes?parentId={parent}"),
            None,
            Some(&s.token),
        )?;
        let rows = v
            .as_array()
            .context("云盘目录响应无效")?
            .iter()
            .map(|x| self.node(x, &s))
            .collect::<Result<Vec<_>>>()?;
        self.session(Some(&s.binding))?;
        Ok(Value::Array(rows))
    }

    /// Publish the private upload only after the current teacher's session and destination are checked.
    pub fn save_board(
        &self,
        binding: &str,
        name: &str,
        parent: Option<&str>,
        bytes: &[u8],
    ) -> Result<Value> {
        let session = self.session(Some(binding))?;
        let name = name.trim();
        ensure!(
            name.chars().count() <= 200
                && name.rsplit_once('.').is_some_and(|(stem, ext)| {
                    !stem.trim().is_empty()
                        && (ext.eq_ignore_ascii_case("olabn") || ext.eq_ignore_ascii_case("rnote"))
                })
                && !name
                    .chars()
                    .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c)),
            "请输入有效的白板文件名"
        );
        ensure!(
            parent.is_none_or(|id| id.is_empty() || node_id(id)),
            "文件夹无效"
        );
        ensure!(
            !bytes.is_empty() && bytes.len() <= WHITEBOARD_FILE_LIMIT,
            "白板文件不能超过 64 MiB"
        );

        let boundary = Uuid::new_v4().simple().to_string();
        // The cloud upload route identifies native board bytes by their legacy .rnote suffix.
        let header = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"board.rnote\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        );
        let trailer = format!("\r\n--{boundary}--\r\n");
        let length = header.len() + bytes.len() + trailer.len();
        let mut body = header.as_bytes().chain(bytes).chain(trailer.as_bytes());
        let response = self
            .http
            .post(self.origin.join(&format!("{RESOURCE}/uploads"))?.as_str())
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .header("Content-Length", length.to_string())
            .header("Origin", self.origin.origin().ascii_serialization())
            .header("Blade-Requested-With", "BladeHttpRequest")
            .header("Authorization", format!("Bearer {}", session.token))
            .send(ureq::SendBody::from_reader(&mut body));
        let data = Self::json_payload(&self.response_bytes(
            response,
            Some(&session.token),
            METADATA_LIMIT,
        )?)?;
        let url = field(&data, "url")?;
        ensure!(
            upload_path(url)?.starts_with("whiteboards/"),
            "云端白板文件地址无效"
        );
        self.session(Some(binding))?;
        let node = self.json(
            &format!("{RESOURCE}/cloud-drive/nodes"),
            Some(&json!({
                "name": name,
                "nodeType": "file",
                "fileUrl": url,
                "parentId": parent.unwrap_or_default(),
                "useDefaultWhiteboardFolder": parent.is_none()
            })),
            Some(&session.token),
        )?;
        let board = self.node(&node, &session)?;
        self.session(Some(binding))?;
        Ok(board)
    }

    /// Fetch metadata again before the bytes. Legacy PC uploads use the resource service's dated static route.
    pub fn read(&self, id: &str, binding: &str) -> Result<DriveFile> {
        ensure!(node_id(id), "云盘文件编号无效");
        let s = self.session(Some(binding))?;
        let path = format!("{RESOURCE}/cloud-drive/nodes/{id}");
        let raw = self.json(&path, None, Some(&s.token))?;
        let node = self.node(&raw, &s)?;
        ensure!(node["id"] == id, "云盘文件编号不匹配");
        let name = field(&node, "name")?.to_owned();
        let mime = node["mime"].as_str().unwrap_or("").to_lowercase();
        let file = match field(&node, "nodeType")? {
            "doc" => DriveFile {
                name,
                mime: match raw["docType"].as_str() {
                    Some("richtext") => "text/html",
                    Some("markdown") => "text/markdown",
                    _ => "text/plain",
                }
                .into(),
                bytes: raw["content"].as_str().unwrap_or("").as_bytes().to_vec(),
            },
            "file" => {
                let size = raw["fileSize"].as_u64().unwrap_or(0);
                ensure!(size <= FILE_LIMIT, "资料超过 128 MiB");
                let source = raw["fileUrl"].as_str().unwrap_or("");
                let remote = if source.is_empty() {
                    format!("{path}/file")
                } else {
                    format!("{RESOURCE}/uploads/files/{}", upload_path(source)?)
                };
                self.session(Some(binding))?;
                let bytes = self.fetch(&remote, None, Some(&s.token), FILE_LIMIT)?;
                ensure!(
                    size == 0 || size == bytes.len() as u64,
                    "云盘文件下载不完整"
                );
                DriveFile { name, mime, bytes }
            }
            _ => bail!("请打开一个文件"),
        };
        self.session(Some(binding))?;
        Ok(file)
    }

    /// Release the classroom immediately. A slow network must not hold the next teacher's sign-in.
    fn revoke(&self, session: Session) {
        let http = self.http.clone();
        let endpoint = self
            .origin
            .join("/api/v1/base/auth/oauth/logout")
            .expect("fixed logout path");
        std::thread::spawn(move || {
            let _ = http
                .post(endpoint.as_str())
                .header("Authorization", format!("Bearer {}", session.token))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send_empty();
        });
    }

    pub fn call(&self, action: &str, args: &Value) -> Result<Value> {
        let id = || field(args, "requestId");
        match action {
            "cloudStart" => self.start(id()?),
            "cloudPoll" => self.poll(id()?),
            "cloudCancel" => {
                let id = id()?;
                let mut state = self.state.lock().unwrap();
                // The exchange may have completed while the user was dismissing this login.
                if state.request == id {
                    state.request.clear();
                    state.attempt = None;
                    if let Some(session) = state.session.take() {
                        self.revoke(session);
                    }
                }
                Ok(Value::Null)
            }
            "cloudStatus" => Ok(self.session(None).map(|s| s.info).unwrap_or(Value::Null)),
            "cloudList" => self.list(args),
            "cloudPlatforms" => {
                let a = self.attempt(id()?)?;
                let v = self.json(
                    &format!("{LOGIN}/browser/discover"),
                    Some(&json!({"username":field(args,"username")?})),
                    None,
                )?;
                self.attempt(&a.id)?;
                ensure!(v["complete"] == true, "账号目录正在同步，请稍后重试");
                Ok(v["candidates"].clone())
            }
            "cloudAuthorize" => {
                let a = self.attempt(id()?)?;
                let v=self.json(&format!("{LOGIN}/browser/authorize"),Some(&json!({"loginCode":a.login_code,
                    "username":field(args,"username")?,"password":field(args,"password")?,"loginDomainId":field(args,"loginDomainId")?,"tenantId":field(args,"tenantId")?})),None)?;
                let mut state = self.state.lock().unwrap();
                let live = state
                    .attempt
                    .as_mut()
                    .filter(|x| x.id == a.id)
                    .context("登录已取消")?;
                live.platform = args["platform"].as_str().map(str::to_owned);
                Ok(json!({"status":v["status"]}))
            }
            "cloudLoginUrl" => Ok(json!(self.attempt(id()?)?.url)),
            "cloudLogout" => {
                let previous = {
                    let mut state = self.state.lock().unwrap();
                    if let Some(binding) = args["binding"].as_str()
                        && !state.session.as_ref().is_some_and(|s| s.binding == binding)
                    {
                        return Ok(Value::Null);
                    }
                    state.request.clear();
                    state.attempt = None;
                    state.session.take()
                };
                if let Some(session) = previous {
                    self.revoke(session);
                }
                Ok(Value::Null)
            }
            _ => bail!("未知云盘操作"),
        }
    }
}

// Only the resource service's own public upload convention may receive an account token.
fn upload_path(value: &str) -> Result<&str> {
    let tail = value
        .strip_prefix("/api/resource/uploads/files/")
        .or_else(|| value.strip_prefix("/api/v1/uploads/files/"))
        .context("不支持的云盘文件地址")?;
    let (folder, file) = tail.split_once('/').context("云盘文件地址无效")?;
    let (id, ext) = file.rsplit_once('.').context("云盘文件地址无效")?;
    ensure!(
        ((folder.len() == 6 && folder.bytes().all(|c| c.is_ascii_digit()))
            || (folder == "whiteboards" && ext == "rnote"))
            && node_id(id)
            && !ext.is_empty()
            && ext.bytes().all(|c| c.is_ascii_alphanumeric()),
        "云盘文件地址无效"
    );
    Ok(tail)
}
