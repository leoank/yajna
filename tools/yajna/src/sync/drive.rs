//! Google Drive: its API as `yajna sync` uses it, and the notebook's folders in it (ADR-0024).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Value};

use crate::sync::oauth::{refresh, urlencode};
use crate::vault::{Page, Res, Vault};

pub(crate) const DOC_MIME: &str = "application/vnd.google-apps.document";

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";

// --- the API ------------------------------------------------------------------------------

pub(crate) struct Api {
    pub(crate) base: String,
    pub(crate) token: String,
    pub(crate) agent: ureq::Agent,
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into()
}

pub(crate) fn reply(
    resp: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    what: &str,
) -> Res<Value> {
    let mut resp = resp.map_err(|e| format!("{what}: {e}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{what}: {e}"))?;
    if status >= 400 {
        return Err(format!("{what}: HTTP {status}: {}", text.trim()));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| format!("{what}: bad JSON: {e}"))
}

impl Api {
    pub(crate) fn new() -> Res<Api> {
        let base = std::env::var("YAJNA_GDOC_API")
            .unwrap_or_else(|_| "https://www.googleapis.com".into())
            .trim_end_matches('/')
            .to_string();
        let agent = agent();
        let token = match std::env::var("YAJNA_GDOC_TOKEN") {
            Ok(t) if !t.is_empty() => t,
            _ => refresh(&agent)?,
        };
        Ok(Api { base, token, agent })
    }

    pub(crate) fn auth(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub(crate) fn get(&self, path: &str) -> Res<Value> {
        let url = format!("{}{path}", self.base);
        reply(
            self.agent
                .get(&url)
                .header("Authorization", &self.auth())
                .call(),
            &format!("GET {path}"),
        )
    }

    pub(crate) fn post_json(&self, path: &str, body: &Value) -> Res<Value> {
        let url = format!("{}{path}", self.base);
        reply(
            self.agent
                .post(&url)
                .header("Authorization", &self.auth())
                .header("Content-Type", "application/json")
                .send(body.to_string()),
            &format!("POST {path}"),
        )
    }

    pub(crate) fn patch_json(&self, path: &str, body: &Value) -> Res<Value> {
        let url = format!("{}{path}", self.base);
        reply(
            self.agent
                .patch(&url)
                .header("Authorization", &self.auth())
                .header("Content-Type", "application/json")
                .send(body.to_string()),
            &format!("PATCH {path}"),
        )
    }

    /// files.create or files.update with a metadata part and an HTML part; Drive converts the
    /// HTML into the Google Doc.
    pub(crate) fn upload(&self, doc_id: Option<&str>, meta: &Value, html: &str) -> Res<Value> {
        let boundary = format!("yajna{:016x}", fastrand::u64(..));
        let body = format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: text/html; charset=UTF-8\r\n\r\n{html}\r\n--{boundary}--\r\n"
        );
        let ctype = format!("multipart/related; boundary={boundary}");
        match doc_id {
            None => {
                let path = "/upload/drive/v3/files?uploadType=multipart&fields=id";
                reply(
                    self.agent
                        .post(&format!("{}{path}", self.base))
                        .header("Authorization", &self.auth())
                        .header("Content-Type", &ctype)
                        .send(body),
                    "create doc",
                )
            }
            Some(id) => {
                let path = format!("/upload/drive/v3/files/{id}?uploadType=multipart&fields=id");
                reply(
                    self.agent
                        .patch(&format!("{}{path}", self.base))
                        .header("Authorization", &self.auth())
                        .header("Content-Type", &ctype)
                        .send(body),
                    &format!("update doc {id}"),
                )
            }
        }
    }

    pub(crate) fn comments(&self, doc_id: &str) -> Res<Vec<Value>> {
        let fields = "comments(id,author(displayName,emailAddress),content,quotedFileContent(value),createdTime,resolved,deleted,replies(author(displayName),content,createdTime,deleted,action)),nextPageToken";
        let mut out = Vec::new();
        let mut page = String::new();
        loop {
            let mut path = format!(
                "/drive/v3/files/{doc_id}/comments?pageSize=100&includeDeleted=false&fields={}",
                urlencode(fields)
            );
            if !page.is_empty() {
                path.push_str(&format!("&pageToken={}", urlencode(&page)));
            }
            let v = self.get(&path)?;
            out.extend(v["comments"].as_array().cloned().unwrap_or_default());
            match v["nextPageToken"].as_str() {
                Some(t) if !t.is_empty() => page = t.to_string(),
                _ => return Ok(out),
            }
        }
    }

    /// A text response: a path under the API, or a full URL (Drive's export links).
    pub(crate) fn get_text(&self, url: &str) -> Res<String> {
        let full = if url.starts_with("http") {
            url.to_string()
        } else {
            format!("{}{url}", self.base)
        };
        let what = format!("GET {}", url.split('?').next().unwrap_or(url));
        let mut resp = self
            .agent
            .get(&full)
            .header("Authorization", &self.auth())
            .call()
            .map_err(|e| format!("{what}: {e}"))?;
        let status = resp.status().as_u16();
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("{what}: {e}"))?;
        if status >= 400 {
            return Err(format!("{what}: HTTP {status}: {}", text.trim()));
        }
        Ok(text)
    }

    /// The doc as Markdown, as Drive exports it.
    pub(crate) fn export(&self, doc_id: &str) -> Res<String> {
        self.get_text(&format!(
            "/drive/v3/files/{doc_id}/export?mimeType=text%2Fmarkdown"
        ))
    }

    /// One revision of the doc as Markdown, through the revision's export link.
    pub(crate) fn revision_export(&self, doc_id: &str, rev: &str) -> Res<String> {
        let v = self.get(&format!(
            "/drive/v3/files/{doc_id}/revisions/{rev}?fields=exportLinks"
        ))?;
        let url = v["exportLinks"]["text/markdown"]
            .as_str()
            .ok_or_else(|| format!("revision {rev} of {doc_id} has no Markdown export"))?;
        self.get_text(url)
    }

    /// The doc's revisions, oldest first, with who made each.
    pub(crate) fn revisions(&self, doc_id: &str) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        let mut page = String::new();
        loop {
            let mut path = format!(
                "/drive/v3/files/{doc_id}/revisions?pageSize=1000&fields={}",
                urlencode("revisions(id,lastModifyingUser(displayName)),nextPageToken")
            );
            if !page.is_empty() {
                path.push_str(&format!("&pageToken={}", urlencode(&page)));
            }
            let v = self.get(&path)?;
            out.extend(v["revisions"].as_array().cloned().unwrap_or_default());
            match v["nextPageToken"].as_str() {
                Some(t) if !t.is_empty() => page = t.to_string(),
                _ => return Ok(out),
            }
        }
    }

    pub(crate) fn last_revision(&self, doc_id: &str) -> Res<String> {
        self.revisions(doc_id)?
            .last()
            .and_then(|r| r["id"].as_str().map(str::to_string))
            .ok_or_else(|| format!("{doc_id} has no revisions"))
    }
}

// --- folders ------------------------------------------------------------------------------

/// Where a page's doc goes in Drive, as a path under the root folder: the page's directory
/// relative to the vault (so `notes/` is not part of it), or relative to the repo for a
/// page in a `[docs]` directory. Empty for the vault's top level.
pub fn drive_path(vault: &Vault, page: &Page) -> String {
    let dir = page.path.parent().unwrap_or(&vault.root);
    let rel_dir = dir
        .strip_prefix(&vault.notes)
        .or_else(|_| dir.strip_prefix(&vault.root))
        .unwrap_or(Path::new(""));
    rel_dir
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn folder_url(id: &str) -> String {
    format!("https://drive.google.com/drive/folders/{id}")
}

pub(crate) fn shown(path: &str) -> &str {
    if path.is_empty() {
        "the root folder"
    } else {
        path
    }
}

/// The Drive folders that mirror the notebook's directories. They are found by the
/// `appProperties` yajna gives them, so every clone and worktree finds the same ones, and
/// created when missing; with the `drive.file` scope yajna sees only folders it made.
pub(crate) struct Folders<'a> {
    pub(crate) api: &'a Api,
    pub(crate) root: String,
    pub(crate) known: BTreeMap<String, String>,
}

impl<'a> Folders<'a> {
    /// The root is `[sync] folder` when set, else a folder named after the notebook's
    /// namespace that yajna creates once in My Drive and finds again by `yajna_notebook`.
    pub(crate) fn open(api: &'a Api, vault: &Vault) -> Res<Folders<'a>> {
        let mut f = Folders {
            api,
            root: String::new(),
            known: BTreeMap::new(),
        };
        f.root = match &vault.cfg.sync.folder {
            Some(id) => id.clone(),
            None => {
                let ns = vault
                    .cfg
                    .namespace
                    .clone()
                    .unwrap_or_else(|| "yajna".into());
                match f.find(&[("yajna_notebook", &ns)])? {
                    Some(id) => id,
                    None => {
                        let id = f.create(&ns, None, &[("yajna_notebook", &ns)])?;
                        crate::out::note(format!(
                            "created the folder {ns} in My Drive for this notebook's docs; share it once with your readers: {}",
                            folder_url(&id)
                        ));
                        id
                    }
                }
            }
        };
        Ok(f)
    }

    pub(crate) fn find(&self, props: &[(&str, &str)]) -> Res<Option<String>> {
        let mut q = format!("mimeType='{FOLDER_MIME}' and trashed=false");
        for (k, v) in props {
            let v = v.replace('\\', "\\\\").replace('\'', "\\'");
            q.push_str(&format!(
                " and appProperties has {{ key='{k}' and value='{v}' }}"
            ));
        }
        let v = self.api.get(&format!(
            "/drive/v3/files?q={}&fields=files(id)&spaces=drive",
            urlencode(&q)
        ))?;
        Ok(v["files"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|f| f["id"].as_str())
            .map(str::to_string))
    }

    pub(crate) fn create(
        &self,
        name: &str,
        parent: Option<&str>,
        props: &[(&str, &str)],
    ) -> Res<String> {
        let app: serde_json::Map<String, Value> = props
            .iter()
            .map(|(k, v)| (k.to_string(), Value::String(v.to_string())))
            .collect();
        let mut meta = json!({"name": name, "mimeType": FOLDER_MIME, "appProperties": app});
        if let Some(p) = parent {
            meta["parents"] = json!([p]);
        }
        let v = self.api.post_json("/drive/v3/files?fields=id", &meta)?;
        v["id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("create folder {name}: no id in the reply"))
    }

    /// The folder for `path` (`thesis/meetings`), made with its parents as needed.
    pub(crate) fn get(&mut self, path: &str) -> Res<String> {
        if path.is_empty() {
            return Ok(self.root.clone());
        }
        if let Some(id) = self.known.get(path) {
            return Ok(id.clone());
        }
        let (parent_path, name) = path.rsplit_once('/').unwrap_or(("", path));
        let parent = self.get(parent_path)?;
        let root = self.root.clone();
        let props = [("yajna_root", root.as_str()), ("yajna_path", path)];
        let id = match self.find(&props)? {
            Some(id) => id,
            None => self.create(name, Some(&parent), &props)?,
        };
        self.known.insert(path.to_string(), id.clone());
        Ok(id)
    }
}
