use super::*;
use axum::extract::Query;
use axum::http::header;
use rusqlite::OptionalExtension;
use std::path::Path;

pub fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE INDEX IF NOT EXISTS events_started ON events(started); CREATE TABLE IF NOT EXISTS event_artifacts(event_id INTEGER NOT NULL,artifact_index INTEGER NOT NULL,mime TEXT NOT NULL,data BLOB NOT NULL,PRIMARY KEY(event_id,artifact_index));")?;
    Ok(())
}
pub fn save_artifacts(a: &Shared, id: i64, content: &[Value]) {
    if id <= 0 {
        return;
    }
    for (i, c) in content
        .iter()
        .filter(|c| string(c, "type") == "image")
        .enumerate()
    {
        let mime = string(c, "mimeType");
        if !matches!(
            mime,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        ) {
            continue;
        }
        if let Ok(data) = base64::engine::general_purpose::STANDARD.decode(string(c, "data")) {
            let _ = a.db.lock().unwrap().execute(
                "INSERT OR REPLACE INTO event_artifacts VALUES(?,?,?,?)",
                params![id, i as i64, mime, data],
            );
        }
    }
}
#[derive(Deserialize)]
#[serde(default)]
struct Filter {
    from: i64,
    to: i64,
    kind: String,
    status: String,
    q: String,
    offset: i64,
    limit: i64,
    tz: i64,
    full: bool,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            from: 0,
            to: 0,
            kind: String::new(),
            status: String::new(),
            q: String::new(),
            offset: 0,
            limit: 150,
            tz: 0,
            full: false,
        }
    }
}
impl Filter {
    fn end(&self) -> i64 {
        if self.to > 0 { self.to } else { ms() + 1 }
    }
    fn params(&self) -> [rusqlite::types::Value; 5] {
        [
            self.from.max(0).into(),
            self.end().into(),
            self.kind.clone().into(),
            self.status.clone().into(),
            self.q.clone().into(),
        ]
    }
}
const WHERE: &str = "started>=?1 AND started<?2 AND (?3='' OR kind=?3 OR (?3='setup' AND kind IN ('auth','context','discovery'))) AND (?4='' OR status=?4) AND (?5='' OR instr(lower(name || ' ' || kind || ' ' || coalesce(input,'') || ' ' || coalesce(output,'')),lower(?5))>0 OR instr(lower(name || ' ' || kind || ' ' || coalesce(input,'') || ' ' || coalesce(output,'')),lower(substr(json_quote(?5),2,length(json_quote(?5))-2)))>0)";
fn parse(s: Option<String>) -> Value {
    s.and_then(|x| serde_json::from_str(&x).ok())
        .unwrap_or(Value::Null)
}
fn clip(s: &str, n: usize) -> String {
    let mut out = s.chars().take(n).collect::<String>();
    if s.chars().nth(n).is_some() {
        out.push('…')
    }
    out
}
fn summary(name: &str, kind: &str, input: &Value, output: &Value) -> (String, String) {
    let request = if name == "initialize" {
        let client = &input["clientInfo"];
        format!(
            "{} {} · MCP {}",
            string(client, "name"),
            string(client, "version"),
            string(input, "protocolVersion")
        )
    } else if let Some(s) = input.get("command").and_then(Value::as_str) {
        s.to_owned()
    } else if let Some(s) = input.get("path").and_then(Value::as_str) {
        s.to_owned()
    } else if let Some(s) = input.get("source").and_then(Value::as_str) {
        format!("{s} → {}", string(input, "destination"))
    } else if let Some(xs) = input.get("paths").and_then(Value::as_array) {
        xs.iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    } else if kind == "auth" {
        string(input, "method").to_owned()
    } else if input.as_object().is_some_and(|v| v.is_empty()) {
        String::new()
    } else {
        input.to_string()
    };
    let result = if name == "initialize" {
        format!(
            "Instructions · {} chars",
            string(output, "instructions").chars().count()
        )
    } else if name == "tools/list" {
        format!("{} tools", output["count"].as_u64().unwrap_or_default())
    } else if let Some(x) = output.as_str() {
        x.to_owned()
    } else if let Some(x) = output.get("content").and_then(Value::as_str) {
        x.to_owned()
    } else if let Some(x) = output.get("output").and_then(Value::as_str) {
        x.to_owned()
    } else if output.get("mimeType").is_some() {
        format!("{} · {} bytes", string(output, "mimeType"), output["bytes"])
    } else if output.is_null() || output.as_object().is_some_and(|x| x.is_empty()) {
        String::new()
    } else {
        output.to_string()
    };
    (clip(&request, 500), clip(&result, 400))
}
fn error(e: impl std::fmt::Display) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error":e.to_string()})),
    )
        .into_response()
}
async fn history(State(a): State<Shared>, Query(f): Query<Filter>) -> Response {
    let db = a.db.lock().unwrap();
    let work = || -> Result<Value> {
        let total: i64 = db.query_row(
            &format!("SELECT count(*) FROM events WHERE {WHERE}"),
            rusqlite::params_from_iter(f.params()),
            |r| r.get(0),
        )?;
        let mut sql=db.prepare(&format!("SELECT id,kind,name,client,started,ended,status,input,output FROM events WHERE {WHERE} ORDER BY started DESC,id DESC LIMIT ?6 OFFSET ?7"))?;
        let mut p = f.params().to_vec();
        p.push(f.limit.clamp(1, 500).into());
        p.push(f.offset.max(0).into());
        let rows=sql.query_map(rusqlite::params_from_iter(p),|r|{
            let name:String=r.get(2)?;let kind:String=r.get(1)?;
            let (request,result)=summary(&name,&kind,&parse(r.get(7)?),&parse(r.get(8)?));
            Ok(json!({"id":r.get::<_,i64>(0)?,"kind":kind,"name":name,"client":r.get::<_,String>(3)?,"started":r.get::<_,i64>(4)?,"ended":r.get::<_,Option<i64>>(5)?,"status":r.get::<_,String>(6)?,"request":request,"result":result}))
        })?.collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(
            json!({"total":total,"events":rows,"offset":f.offset.max(0),"limit":f.limit.clamp(1,500)}),
        )
    };
    match work() {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(e),
    }
}
async fn detail(State(a): State<Shared>, AxPath(id): AxPath<i64>) -> Response {
    let db = a.db.lock().unwrap();
    let work = || -> Result<Option<Value>> {
        let row=db.query_row("SELECT id,kind,name,client,started,ended,status,input,output FROM events WHERE id=?",[id],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"client":r.get::<_,String>(3)?,"started":r.get::<_,i64>(4)?,"ended":r.get::<_,Option<i64>>(5)?,"status":r.get::<_,String>(6)?,"input":parse(r.get(7)?),"output":parse(r.get(8)?)}))).optional()?;
        let Some(mut row) = row else { return Ok(None) };
        let mut q=db.prepare("SELECT artifact_index,mime,length(data) FROM event_artifacts WHERE event_id=? ORDER BY artifact_index")?;
        row["artifacts"]=json!(q.query_map([id],|r|Ok(json!({"index":r.get::<_,i64>(0)?,"mime":r.get::<_,String>(1)?,"bytes":r.get::<_,i64>(2)?})))?.collect::<std::result::Result<Vec<_>,_>>()?);
        Ok(Some(row))
    };
    match work() {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => error(e),
    }
}
async fn artifact(State(a): State<Shared>, AxPath((id, index)): AxPath<(i64, i64)>) -> Response {
    let db = a.db.lock().unwrap();
    match db
        .query_row(
            "SELECT mime,data FROM event_artifacts WHERE event_id=? AND artifact_index=?",
            params![id, index],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
        )
        .optional()
    {
        Ok(Some((mime, data))) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            ],
            data,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => error(e),
    }
}
const TIMELINE_LIMIT: i64 = 2000;
async fn timeline(State(a): State<Shared>, Query(f): Query<Filter>) -> Response {
    let db = a.db.lock().unwrap();
    let work = || -> Result<Value> {
        let (first,last,count):(Option<i64>,Option<i64>,i64)=db.query_row(&format!("SELECT min(started),max(coalesce(ended,started)),count(*) FROM events WHERE {WHERE}"),rusqlite::params_from_iter(f.params()),|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let now = ms();
        let from = if f.from > 0 {
            f.from
        } else {
            first.unwrap_or(now - 1)
        };
        let to = (if f.to > 0 {
            f.to
        } else {
            last.unwrap_or(now).max(from + 1)
        })
        .max(from + 1);
        let mut q=db.prepare(&format!("SELECT id,kind,name,started,ended,status FROM events WHERE {WHERE} ORDER BY started DESC,id DESC LIMIT {TIMELINE_LIMIT}"))?;
        let mut events=q.query_map(rusqlite::params_from_iter(f.params()),|r|Ok(json!({"id":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"started":r.get::<_,i64>(3)?,"ended":r.get::<_,Option<i64>>(4)?,"status":r.get::<_,String>(5)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
        events.reverse();
        Ok(json!({"from":from,"to":to,"total":count,"events":events}))
    };
    match work() {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(e),
    }
}
#[derive(Default, Serialize)]
struct Counts {
    calls: i64,
    errors: i64,
    success: i64,
    completed: i64,
    duration_ms: i64,
    last: i64,
}
impl Counts {
    fn add(&mut self, start: i64, end: Option<i64>, status: &str) {
        self.calls += 1;
        self.last = self.last.max(start);
        if status == "error" {
            self.errors += 1
        }
        if status == "success" {
            self.success += 1
        }
        if let Some(end) = end {
            self.completed += 1;
            self.duration_ms += (end - start).max(0)
        }
    }
}
fn tops(map: HashMap<String, Counts>, limit: usize) -> Vec<Value> {
    let mut rows = map.into_iter().collect::<Vec<_>>();
    rows.sort_by(|a, b| b.1.calls.cmp(&a.1.calls).then(b.1.last.cmp(&a.1.last)));
    rows.truncate(limit);
    rows.into_iter().map(|(name,v)|json!({"name":name,"calls":v.calls,"errors":v.errors,"completed":v.completed,"duration_ms":v.duration_ms,"last":v.last})).collect()
}
fn folder(path: &str, is_dir: bool) -> Option<String> {
    if path.starts_with("http://") || path.starts_with("https://") {
        return None;
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return None;
    }
    let f = if is_dir { p } else { p.parent()? };
    Some(f.to_string_lossy().into_owned())
}
async fn analytics(State(a): State<Shared>, Query(f): Query<Filter>) -> Response {
    let db = a.db.lock().unwrap();
    let work = || -> Result<Value> {
        let mut total = Counts::default();
        let mut tools = Counts::default();
        let mut types = HashMap::<String, Counts>::new();
        let mut tool_counts = HashMap::<String, Counts>::new();
        let mut paths = HashMap::<String, Counts>::new();
        let mut commands = HashMap::<String, Counts>::new();
        let mut days = HashMap::<i64, Counts>::new();
        let mut hours = [0i64; 24];
        let mut recent = Vec::new();
        let tz = f.tz.clamp(-840, 840) * 60_000;
        let mut sql=db.prepare(&format!("SELECT id,kind,name,started,ended,status,input FROM events WHERE {WHERE} ORDER BY started DESC"))?;
        let mut rows = sql.query(rusqlite::params_from_iter(f.params()))?;
        while let Some(r) = rows.next()? {
            let id: i64 = r.get(0)?;
            let kind: String = r.get(1)?;
            let name: String = r.get(2)?;
            let start: i64 = r.get(3)?;
            let end: Option<i64> = r.get(4)?;
            let status: String = r.get(5)?;
            total.add(start, end, &status);
            types
                .entry(kind.clone())
                .or_default()
                .add(start, end, &status);
            if kind != "tool" {
                continue;
            }
            tools.add(start, end, &status);
            tool_counts
                .entry(name.clone())
                .or_default()
                .add(start, end, &status);
            days.entry((start + tz).div_euclid(86_400_000))
                .or_default()
                .add(start, end, &status);
            hours[((start + tz).div_euclid(3_600_000).rem_euclid(24)) as usize] += 1;
            let input = parse(r.get(6)?);
            let mut seen = HashSet::new();
            let dir = matches!(
                name.as_str(),
                "create_directory" | "list_directory" | "search_files" | "start_search"
            );
            for k in ["path", "source", "destination", "cwd"] {
                if let Some(p) = input
                    .get(k)
                    .and_then(Value::as_str)
                    .and_then(|p| folder(p, dir || k == "cwd"))
                {
                    seen.insert(p);
                }
            }
            if let Some(xs) = input.get("paths").and_then(Value::as_array) {
                for x in xs.iter().filter_map(Value::as_str) {
                    if let Some(p) = folder(x, false) {
                        seen.insert(p);
                    }
                }
            }
            for p in seen {
                paths.entry(p).or_default().add(start, end, &status)
            }
            if matches!(name.as_str(), "shell" | "start_process") {
                if let Some(c) = input.get("command").and_then(Value::as_str) {
                    let cwd = string(&input, "cwd");
                    commands
                        .entry(format!("{cwd}\n{c}"))
                        .or_default()
                        .add(start, end, &status);
                    if recent.len() < 100 {
                        recent.push(
                            json!({"id":id,"command":c,"cwd":cwd,"started":start,"status":status}),
                        );
                    }
                }
            }
        }
        let mut daily = days.into_iter().collect::<Vec<_>>();
        daily.sort_by_key(|(d, _)| *d);
        let folder_count = paths.len();
        let limit = if f.full { usize::MAX } else { 100 };
        let commands = tops(commands, limit)
            .into_iter()
            .map(|mut v| {
                let x = v["name"].as_str().unwrap_or("").to_owned();
                let (cwd, cmd) = x.split_once('\n').unwrap_or(("", &x));
                v["cwd"] = json!(cwd);
                v["command"] = json!(cmd);
                v.as_object_mut().unwrap().remove("name");
                v
            })
            .collect::<Vec<_>>();
        Ok(
            json!({"total":total,"tools":tools,"types":tops(types,20),"operations":tops(tool_counts,limit),"folder_count":folder_count,"folders":tops(paths,limit),"commands":commands,"recent_commands":recent,"days":daily.into_iter().map(|(day,c)|json!({"day":day,"calls":c.calls,"errors":c.errors,"duration_ms":c.duration_ms})).collect::<Vec<_>>(),"hours":hours}),
        )
    };
    match work() {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(e),
    }
}
async fn calendar(State(a): State<Shared>, Query(f): Query<Filter>) -> Response {
    let db = a.db.lock().unwrap();
    let work = || -> Result<Value> {
        let tz = f.tz.clamp(-840, 840) * 60_000;
        let mut q = db.prepare("SELECT (started + ?1) / 86400000 AS day, count(*), sum(kind='tool'), sum(status='error'), max(coalesce(ended,started)) FROM events GROUP BY day ORDER BY day")?;
        let days = q.query_map([tz], |r| Ok(json!({"day":r.get::<_,i64>(0)?,"events":r.get::<_,i64>(1)?,"tools":r.get::<_,i64>(2)?,"errors":r.get::<_,i64>(3)?,"updated":r.get::<_,i64>(4)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(json!({"days":days}))
    };
    match work() {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(e),
    }
}
pub fn router() -> Router<Shared> {
    Router::new()
        .route("/api/history", get(history))
        .route("/api/history/{id}", get(detail))
        .route("/api/timeline", get(timeline))
        .route("/api/analytics", get(analytics))
        .route("/api/calendar", get(calendar))
        .route("/api/artifacts/{id}/{index}", get(artifact))
}
