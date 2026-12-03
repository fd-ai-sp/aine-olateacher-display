use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub request_id: String,
    pub target_device_id: String,
    pub display_name: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub sha256: String,
}

impl Manifest {
    fn extension(&self) -> Result<&'static str> {
        Ok(match self.content_type.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "application/pdf" => "pdf",
            "text/html" => "html",
            _ => anyhow::bail!("此版本支持 PNG、JPEG、PDF 和单文件 HTML"),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub transfer_id: String,
    pub state: String,
    pub sha256: String,
    pub size_bytes: u64,
}

pub struct SavedFile {
    pub id: String,
    pub display_name: String,
    pub sender_id: String,
    pub sender_name: String,
    pub saved_at: i64,
    pub content_type: String,
    pub path: PathBuf,
}

pub struct Inbox {
    root: PathBuf,
    device: String,
    db: Mutex<Connection>,
    // Recovery must never clean up an upload owned by a second process.
    _lock: File,
}

impl Inbox {
    pub fn open(root: &Path, device: &str) -> Result<Self> {
        fs::create_dir_all(root)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("inbox.lock"))?;
        lock.try_lock()?;
        let db = Connection::open(root.join("inbox.sqlite3"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS transfers (
            id TEXT PRIMARY KEY, sender TEXT NOT NULL, sender_name TEXT NOT NULL,
            request_id TEXT NOT NULL, manifest TEXT NOT NULL, state TEXT NOT NULL,
            saved_at INTEGER NOT NULL DEFAULT 0, UNIQUE(sender,request_id))",
        )?;
        // A rename precedes the SQLite commit. Only a completely verified file gets its final name.
        {
            let mut stmt = db.prepare(
                "SELECT id, manifest, state FROM transfers WHERE state IN ('receiving','saved')",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?;
            for row in rows {
                let (id, json, state) = row?;
                let m: Manifest = serde_json::from_str(&json)?;
                let path = Self::file_path(root, &id, &m)?;
                let mut intact = fs::metadata(&path)
                    .is_ok_and(|meta| meta.is_file() && meta.len() == m.size_bytes);
                if intact && state == "receiving" {
                    let mut digest = Sha256::new();
                    std::io::copy(&mut File::open(&path)?, &mut digest)?;
                    intact = format!("{:x}", digest.finalize()) == m.sha256;
                }
                if !intact || state != "saved" {
                    db.execute(
                        "UPDATE transfers SET state=?1, saved_at=?2 WHERE id=?3",
                        params![if intact { "saved" } else { "failed" }, now(), id],
                    )?;
                }
            }
        }
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|s| s == "part")
            {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(Self {
            root: root.into(),
            device: device.into(),
            db: Mutex::new(db),
            _lock: lock,
        })
    }

    fn file_path(root: &Path, id: &str, m: &Manifest) -> Result<PathBuf> {
        Ok(root.join(format!("{}.{}", Uuid::parse_str(id)?, m.extension()?)))
    }

    pub fn create(&self, sender: &str, sender_name: &str, m: &Manifest) -> Result<Receipt> {
        m.extension()?;
        ensure!(m.target_device_id == self.device, "目标大屏不匹配");
        ensure!(
            !m.display_name.trim().is_empty()
                && m.display_name.len() <= 400
                && !m.display_name.chars().any(char::is_control),
            "资料名无效"
        );
        ensure!(
            !m.request_id.is_empty()
                && m.request_id.len() <= 100
                && m.size_bytes > 0
                && m.size_bytes <= 128 * 1024 * 1024
                && m.sha256.len() == 64
                && m.sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "资料清单无效"
        );
        let json = serde_json::to_string(m)?;
        let db = self.db.lock().unwrap();
        db.execute(
            "INSERT INTO transfers(id,sender,sender_name,request_id,manifest,state)
            VALUES(?1,?2,?3,?4,?5,'pending') ON CONFLICT(sender,request_id) DO NOTHING",
            params![
                Uuid::new_v4().to_string(),
                sender,
                sender_name,
                m.request_id,
                json
            ],
        )?;
        let (id, state, previous): (String, String, String) = db.query_row(
            "SELECT id,state,manifest FROM transfers WHERE sender=?1 AND request_id=?2",
            params![sender, m.request_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        ensure!(previous == json, "相同发送号的资料已发生变化，请重新发送");
        Ok(Self::receipt(&id, state, m))
    }

    fn receipt(id: &str, state: String, m: &Manifest) -> Receipt {
        Receipt {
            transfer_id: id.into(),
            state,
            sha256: m.sha256.clone(),
            size_bytes: m.size_bytes,
        }
    }

    fn lookup(db: &Connection, sender: &str, id: &str) -> Result<(Manifest, String)> {
        let row: Option<(String, String)> = db
            .query_row(
                "SELECT manifest,state FROM transfers WHERE sender=?1 AND id=?2",
                params![sender, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (json, state) = row.ok_or_else(|| anyhow::anyhow!("找不到该发送记录"))?;
        Ok((serde_json::from_str(&json)?, state))
    }

    pub fn status(&self, sender: &str, id: &str) -> Result<Receipt> {
        let (m, state) = Self::lookup(&self.db.lock().unwrap(), sender, id)?;
        Ok(Self::receipt(id, state, &m))
    }

    /// Reserve a single writer, then release the database while bytes arrive. A retry can
    /// recover a lost response without creating another receipt or overwriting a namesake.
    pub fn upload(&self, sender: &str, id: &str, mut body: impl Read) -> Result<Receipt> {
        let m = {
            let db = self.db.lock().unwrap();
            let (m, state) = Self::lookup(&db, sender, id)?;
            if state == "saved" {
                return Ok(Self::receipt(id, state, &m));
            }
            ensure!(state != "receiving", "资料正在接收");
            db.execute("UPDATE transfers SET state='receiving' WHERE id=?1", [id])?;
            m
        };
        let destination = Self::file_path(&self.root, id, &m)?;
        let write_file = || -> Result<()> {
            let mut tmp = tempfile::Builder::new()
                .suffix(".part")
                .tempfile_in(&self.root)?;
            let mut digest = Sha256::new();
            let mut size = 0_u64;
            let mut buf = [0; 32 * 1024];
            loop {
                let n = body.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                ensure!(size <= m.size_bytes, "资料大小超出清单");
                tmp.write_all(&buf[..n])?;
                digest.update(&buf[..n]);
            }
            ensure!(
                size == m.size_bytes && format!("{:x}", digest.finalize()) == m.sha256,
                "文件大小或 SHA-256 校验失败"
            );
            tmp.as_file().sync_all()?;
            tmp.persist(destination)?;
            Ok(())
        };
        let result = write_file();
        let state = if result.is_ok() { "saved" } else { "failed" };
        self.db.lock().unwrap().execute(
            "UPDATE transfers SET state=?1, saved_at=?2 WHERE id=?3",
            params![state, now(), id],
        )?;
        result?;
        Ok(Self::receipt(id, state.into(), &m))
    }

    pub fn saved(&self) -> Result<Vec<SavedFile>> {
        let db = self.db.lock().unwrap();
        let mut stmt = db.prepare("SELECT id,manifest,sender_name,saved_at,sender FROM transfers WHERE state='saved' ORDER BY saved_at DESC,rowid DESC")?;
        let mut rows = stmt.query([])?;
        let mut files = Vec::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let m: Manifest = serde_json::from_str(&row.get::<_, String>(1)?)?;
            let path = Self::file_path(&self.root, &id, &m)?;
            files.push(SavedFile {
                id,
                path,
                display_name: m.display_name,
                content_type: m.content_type,
                sender_name: row.get(2)?,
                sender_id: row.get(4)?,
                saved_at: row.get(3)?,
            });
        }
        Ok(files)
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
