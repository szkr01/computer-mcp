#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod auth;
mod documents;
mod history;
mod screenshot;
mod tools;
mod tray;
use anyhow::{Result, anyhow};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path as AxPath, State},
    http::{HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response, Sse, sse::Event},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;
use tokio_stream::{StreamExt, wrappers::BroadcastStream};
const PUBLIC_PORT: u16 = 18765;
const ADMIN_PORT: u16 = 18766;
const ADMIN_URL: &str = "http://127.0.0.1:18766";
const VERSION: &str = "2025-11-25";
fn ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}
fn now() -> i64 {
    ms() / 1000
}
fn random() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn eq(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq;
    a.as_bytes().ct_eq(b.as_bytes()).into()
}
fn string<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn rpc_error(id: Value, code: i32, message: &str) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})).into_response()
}
#[derive(Clone, Serialize, Deserialize)]
struct Config {
    issuer: String,
    passphrase: String,
    instructions: String,
    disabled: HashSet<String>,
}
struct App {
    data: PathBuf,
    cfg: Mutex<Config>,
    db: Mutex<Connection>,
    changes: broadcast::Sender<()>,
    processes: Mutex<HashMap<String, Arc<tools::Process>>>,
    searches: Mutex<HashMap<String, Arc<tools::Search>>>,
}
type Shared = Arc<App>;
impl App {
    fn issuer(&self) -> String {
        self.cfg.lock().unwrap().issuer.clone()
    }
    fn resource(&self) -> String {
        self.issuer() + "/mcp"
    }
    fn save(&self) -> Result<()> {
        fs::write(
            self.data.join("config.json"),
            serde_json::to_vec_pretty(&*self.cfg.lock().unwrap())?,
        )?;
        Ok(())
    }
    fn event(&self, kind: &str, name: &str, client: &str, input: &Value) -> i64 {
        let db = self.db.lock().unwrap();
        match db.execute(
            "INSERT INTO events(kind,name,client,started,status,input) VALUES(?,?,?,?,?,?)",
            params![kind, name, client, ms(), "running", input.to_string()],
        ) {
            Ok(_) => {
                let id = db.last_insert_rowid();
                let _ = self.changes.send(());
                id
            }
            Err(_) => 0,
        }
    }
    fn finish(&self, id: i64, status: &str, output: &Value) {
        let _ = self.db.lock().unwrap().execute(
            "UPDATE events SET ended=?,status=?,output=? WHERE id=?",
            params![ms(), status, output.to_string(), id],
        );
        let _ = self.changes.send(());
    }
    fn event_list(&self, limit: i64) -> Vec<Value> {
        let db = self.db.lock().unwrap();
        let mut q=db.prepare("SELECT id,kind,name,client,started,ended,status,input,output FROM events ORDER BY id DESC LIMIT ?").unwrap();
        q.query_map([limit],|r| {
            let parse=|i| { let s:Option<String>=r.get(i).unwrap_or(None);s.and_then(|x|serde_json::from_str::<Value>(&x).ok()).unwrap_or(Value::Null) };
            Ok(json!({"id":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"client":r.get::<_,String>(3)?,"started":r.get::<_,i64>(4)?,"ended":r.get::<_,Option<i64>>(5)?,"status":r.get::<_,String>(6)?,"input":parse(7),"output":parse(8)}))
        }).unwrap().filter_map(std::result::Result::ok).collect()
    }
}
fn init() -> Result<Shared> {
    let data = PathBuf::from(std::env::var("LOCALAPPDATA")?).join("ComputerMCP");
    fs::create_dir_all(&data)?;
    let cfg_file = data.join("config.json");
    let cfg: Config = if cfg_file.exists() {
        serde_json::from_slice(&fs::read(&cfg_file)?)?
    } else {
        let raw = tools::native_command("tailscale.exe", &["status", "--json"])?;
        let t: Value = serde_json::from_str(&raw)?;
        let host = t["Self"]["DNSName"]
            .as_str()
            .ok_or_else(|| anyhow!("Tailscale is not connected"))?
            .trim_end_matches('.');
        if host.is_empty() {
            return Err(anyhow!("Missing Tailscale hostname"));
        }
        let c=Config{issuer:format!("https://{host}"),passphrase:random(),instructions:"You are operating the user's Windows PC. Prefer PowerShell. Use explicit absolute paths and working directories. Inspect existing files before modifying them. Preserve unrelated user data. Use long-running process sessions for interactive commands.".into(),disabled:HashSet::new()};
        fs::write(&cfg_file, serde_json::to_vec_pretty(&c)?)?;
        c
    };
    let db = Connection::open(data.join("state.sqlite3"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS clients(id TEXT PRIMARY KEY, secret TEXT, method TEXT NOT NULL, redirects TEXT NOT NULL); CREATE TABLE IF NOT EXISTS pending(id TEXT PRIMARY KEY,payload TEXT NOT NULL,expires INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS codes(id TEXT PRIMARY KEY,payload TEXT NOT NULL,expires INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS access(id TEXT PRIMARY KEY,client TEXT NOT NULL,expires INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS refresh(id TEXT PRIMARY KEY,client TEXT NOT NULL,expires INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY AUTOINCREMENT,kind TEXT NOT NULL,name TEXT NOT NULL,client TEXT NOT NULL,started INTEGER NOT NULL,ended INTEGER,status TEXT NOT NULL,input TEXT,output TEXT); UPDATE events SET status='interrupted',ended=started WHERE status='running';")?;
    history::init(&db)?;
    Ok(Arc::new(App {
        data,
        cfg: Mutex::new(cfg),
        db: Mutex::new(db),
        changes: broadcast::channel(128).0,
        processes: Mutex::new(HashMap::new()),
        searches: Mutex::new(HashMap::new()),
    }))
}
async fn public_guard(State(a): State<Shared>, req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    let host = h.get("host").and_then(|x| x.to_str().ok()).unwrap_or("");
    let issuer = a.issuer();
    if host != issuer.trim_start_matches("https://")
        && host != format!("127.0.0.1:{PUBLIC_PORT}")
        && host != format!("localhost:{PUBLIC_PORT}")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}
async fn admin_guard(req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    if h.get("host").and_then(|v| v.to_str().ok()) != Some("127.0.0.1:18766") {
        return StatusCode::FORBIDDEN.into_response();
    }
    if req.method() != axum::http::Method::GET
        && (h.get("origin").and_then(|v| v.to_str().ok()) != Some(ADMIN_URL)
            || h.get("x-computer-mcp").and_then(|v| v.to_str().ok()) != Some("1"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(axum::http::header::CONTENT_SECURITY_POLICY,axum::http::HeaderValue::from_static("default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'"));
    response
}
async fn mcp(State(a): State<Shared>, h: HeaderMap, req: Request<Body>) -> Response {
    let client = match auth::bearer(&a, &h) {
        Some(c) => c,
        None => return auth::challenge(&a),
    };
    if let Some(origin) = h.get("origin").and_then(|v| v.to_str().ok()) {
        if origin != a.issuer() && origin != "https://gemini.google.com" {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    if req.method() != axum::http::Method::POST {
        return (StatusCode::METHOD_NOT_ALLOWED, [("allow", "POST")]).into_response();
    }
    let body = match axum::body::to_bytes(req.into_body(), 8 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return rpc_error(Value::Null, -32700, "Parse error"),
    };
    if !v.is_object() || string(&v, "jsonrpc") != "2.0" {
        return rpc_error(Value::Null, -32600, "Invalid Request");
    }
    let method = string(&v, "method");
    if v.get("id").is_none() {
        return StatusCode::ACCEPTED.into_response();
    }
    let id = v["id"].clone();
    let p = v.get("params").cloned().unwrap_or(json!({}));
    let reply = match method {
        "initialize" => {
            let cfg = a.cfg.lock().unwrap().clone();
            let protocol = match string(&p, "protocolVersion") {
                "2025-03-26" | "2025-06-18" | "2025-11-25" => string(&p, "protocolVersion"),
                _ => VERSION,
            };
            let r = json!({"protocolVersion":protocol,"capabilities":{"tools":{}},"serverInfo":{"name":"computer-mcp","version":env!("CARGO_PKG_VERSION")},"instructions":cfg.instructions});
            let e = a.event("context", "initialize", &client, &p);
            a.finish(e, "success", &r);
            r
        }
        "ping" => json!({}),
        "tools/list" => {
            let cfg = a.cfg.lock().unwrap();
            let r = json!({"tools":tools::catalog().into_iter().filter(|t|!cfg.disabled.contains(string(t,"name"))).collect::<Vec<_>>()});
            drop(cfg);
            let e = a.event("discovery", "tools/list", &client, &json!({}));
            a.finish(
                e,
                "success",
                &json!({"count":r["tools"].as_array().unwrap().len()}),
            );
            r
        }
        "tools/call" => {
            let name = string(&p, "name").to_owned();
            let args = p.get("arguments").cloned().unwrap_or(json!({}));
            let e = a.event("tool", &name, &client, &args);
            let enabled = !a.cfg.lock().unwrap().disabled.contains(&name);
            let r = if !enabled {
                Err(anyhow!("Tool is disabled"))
            } else {
                tools::call(a.clone(), &name, args).await
            };
            match r {
                Ok(v) => {
                    let (content, meta) = documents::mcp_content(&v);
                    history::save_artifacts(&a, e, &content);
                    a.finish(e, "success", &meta);
                    json!({"content":content,"isError":false})
                }
                Err(e2) => {
                    let s = e2.to_string();
                    a.finish(e, "error", &json!(s));
                    json!({"content":[{"type":"text","text":s}],"isError":true})
                }
            }
        }
        _ => return rpc_error(id, -32601, "Method not found"),
    };
    Json(json!({"jsonrpc":"2.0","id":id,"result":reply})).into_response()
}
async fn admin_index() -> Html<&'static str> {
    Html(include_str!("../ui/index.html"))
}
async fn admin_config(State(a): State<Shared>) -> Json<Value> {
    let cfg = a.cfg.lock().unwrap().clone();
    Json(
        json!({"issuer":cfg.issuer,"mcp_url":a.resource(),"passphrase":cfg.passphrase,"instructions":cfg.instructions,"disabled":cfg.disabled,"tools":tools::catalog(),"version":env!("CARGO_PKG_VERSION"),"protocol":VERSION}),
    )
}
async fn update_config(State(a): State<Shared>, Json(v): Json<Value>) -> Response {
    {
        let mut c = a.cfg.lock().unwrap();
        if let Some(s) = v.get("instructions").and_then(Value::as_str) {
            c.instructions = s.to_owned()
        }
        if let Some(xs) = v.get("disabled").and_then(Value::as_array) {
            c.disabled = xs
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| tools::catalog().iter().any(|t| string(t, "name") == *s))
                .map(str::to_owned)
                .collect()
        }
    }
    match a.save() {
        Ok(_) => {
            let _ = a.changes.send(());
            Json(json!({"ok":true})).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
async fn events(State(a): State<Shared>) -> Json<Value> {
    Json(json!(a.event_list(1000)))
}
async fn stream(
    State(a): State<Shared>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, std::convert::Infallible>>> {
    let s = BroadcastStream::new(a.changes.subscribe())
        .filter_map(|v| v.ok().map(|_| Ok(Event::default().data("update"))));
    Sse::new(s).keep_alive(axum::response::sse::KeepAlive::default())
}
async fn admin_processes(State(a): State<Shared>) -> Json<Value> {
    Json(tools::sessions(&a))
}
async fn admin_output(State(a): State<Shared>, AxPath(id): AxPath<String>) -> Response {
    let p = a.processes.lock().unwrap().get(&id).cloned();
    match p {
        Some(p) => Json(tools::proc_page(&p, 0, 200000)).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn admin_clients(State(a): State<Shared>) -> Json<Value> {
    let db = a.db.lock().unwrap();
    let mut q=db.prepare("SELECT c.id,c.method,c.redirects,(SELECT count(*) FROM access a WHERE a.client=c.id AND a.expires>?), (SELECT count(*) FROM refresh r WHERE r.client=c.id AND r.expires>?) FROM clients c").unwrap();
    let rows=q.query_map(params![now(),now()],|r|Ok(json!({"id":r.get::<_,String>(0)?,"method":r.get::<_,String>(1)?,"redirects":serde_json::from_str::<Value>(&r.get::<_,String>(2)?).unwrap_or(Value::Null),"access":r.get::<_,i64>(3)?,"refresh":r.get::<_,i64>(4)?}))).unwrap().filter_map(std::result::Result::ok).collect::<Vec<_>>();
    Json(json!(rows))
}
async fn revoke_client(State(a): State<Shared>, AxPath(id): AxPath<String>) -> Json<Value> {
    let db = a.db.lock().unwrap();
    for table in ["access", "refresh", "clients"] {
        let col = if table == "clients" { "id" } else { "client" };
        let _ = db.execute(&format!("DELETE FROM {table} WHERE {col}=?"), [&id]);
    }
    let _ = a.changes.send(());
    Json(json!({"ok":true}))
}
async fn status(State(a): State<Shared>) -> Json<Value> {
    let res = tokio::task::spawn_blocking(|| {
        tools::native_command("tailscale.exe", &["funnel", "status"])
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default();
    Json(json!({"funnel":res,"server":"running","mcp":a.resource(),"admin":ADMIN_URL}))
}
async fn health() -> Json<Value> {
    Json(json!({"status":"ok"}))
}
async fn run(a: Shared) -> Result<()> {
    let public = Router::new()
        .route("/mcp", axum::routing::any(mcp))
        .route("/health", get(health))
        .merge(auth::router())
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(a.clone(), public_guard))
        .with_state(a.clone());
    let admin = Router::new()
        .route("/", get(admin_index))
        .route("/api/config", get(admin_config).put(update_config))
        .route("/api/events", get(events))
        .merge(history::router())
        .route("/api/stream", get(stream))
        .route("/api/processes", get(admin_processes))
        .route("/api/processes/{id}/output", get(admin_output))
        .route("/api/clients", get(admin_clients))
        .route("/api/clients/{id}/revoke", post(revoke_client))
        .route("/api/status", get(status))
        .layer(middleware::from_fn(admin_guard))
        .with_state(a);
    let p = tokio::net::TcpListener::bind(("127.0.0.1", PUBLIC_PORT)).await?;
    let q = tokio::net::TcpListener::bind(("127.0.0.1", ADMIN_PORT)).await?;
    tokio::try_join!(axum::serve(p, public), axum::serve(q, admin))?;
    Ok(())
}
fn main() {
    let a = match init() {
        Ok(x) => x,
        Err(e) => {
            tray::error(&e.to_string());
            return;
        }
    };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let data = a.data.clone();
    if std::env::args().any(|x| x == "--headless") {
        if let Err(e) = rt.block_on(run(a)) {
            let _ = fs::write(data.join("startup-error.txt"), e.to_string());
        }
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    rt.spawn(async move {
        if let Err(e) = run(a).await {
            let _ = fs::write(data.join("startup-error.txt"), e.to_string());
            let _ = tx.send(e.to_string());
        }
    });
    tray::run(rx);
}
