use super::*;
use anyhow::bail;
use base64::engine::general_purpose::STANDARD;
use globset::Glob;
use regex::Regex;
use std::io::Write as SyncWrite;
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{ChildStdin, Command as AsyncCommand},
};
use walkdir::WalkDir;

fn obj(props: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":props,"required":required,"additionalProperties":false})
}
fn s(desc: &str) -> Value {
    json!({"type":"string","description":desc})
}
fn n(desc: &str, default: i64) -> Value {
    json!({"type":"integer","description":desc,"default":default})
}
fn b(desc: &str, default: bool) -> Value {
    json!({"type":"boolean","description":desc,"default":default})
}
fn tool(name: &str, desc: &str, props: Value, required: &[&str], read: bool) -> Value {
    json!({"name":name,"description":desc,"inputSchema":obj(props,required),"annotations":{"readOnlyHint":read,"destructiveHint":!read,"idempotentHint":read,"openWorldHint":matches!(name,"shell"|"start_process"|"interact_with_process"|"read_file"|"read_multiple_files")}})
}
pub fn catalog() -> Vec<Value> {
    vec![
        tool(
            "take_screenshot",
            "Capture the current Windows desktop as a PNG image. Defaults to all monitors; use primary for the primary monitor only.",
            json!({"display":{"type":"string","enum":["all","primary"],"description":"Display to capture","default":"all"}}),
            &[],
            true,
        ),
        tool(
            "read_file",
            "Read local text, PDF, DOCX, Excel, image, HTTP(S) URL, or base64-encoded binary. Return selected lines or cells.",
            json!({"path":s("Absolute Windows path or URL"),"start_line":n("1-based first line or row",1),"max_lines":n("Maximum lines or rows",500),"encoding":s("utf-8, shift_jis, utf-16le, base64, xml (DOCX raw XML)"),"sheet":s("Excel sheet name or zero-based index"),"range":s("Excel range, e.g. A1:D20")}),
            &["path"],
            true,
        ),
        tool(
            "read_multiple_files",
            "Read several text/PDF files or URLs in one request.",
            json!({"paths":{"type":"array","items":{"type":"string"}},"max_lines":n("Lines per file",500),"encoding":s("Text encoding")}),
            &["paths"],
            true,
        ),
        tool(
            "write_file",
            "Create, replace, or append text/DOCX or create Excel spreadsheet. Creates parent folders.",
            json!({"path":s("Absolute path"),"content":s("Text, base64, or JSON 2D array for XLSX"),"append":b("Append instead of replace",false),"encoding":s("Text encoding or base64"),"sheet":s("Excel sheet name")}),
            &["path", "content"],
            false,
        ),
        tool(
            "edit_file",
            "Exact text or DOCX document.xml replacement; abort if match count differs (DOCX encoding=xml).",
            json!({"path":s("Absolute path"),"old_text":s("Exact text"),"new_text":s("Replacement"),"expected_count":n("Required match count",1),"encoding":s("Text encoding")}),
            &["path", "old_text", "new_text"],
            false,
        ),
        tool(
            "create_directory",
            "Create a directory and parents.",
            json!({"path":s("Absolute path")}),
            &["path"],
            false,
        ),
        tool(
            "list_directory",
            "List direct children or recursive children to a specified depth.",
            json!({"path":s("Absolute directory"),"depth":n("Depth, 1 = direct children",1),"max_entries":n("Maximum entries",500)}),
            &["path"],
            true,
        ),
        tool(
            "get_file_info",
            "Inspect file type, bytes, timestamps, and read-only attribute.",
            json!({"path":s("Absolute path")}),
            &["path"],
            true,
        ),
        tool(
            "move_file",
            "Move or rename a file or directory. Destination must not exist.",
            json!({"source":s("Source path"),"destination":s("Destination path")}),
            &["source", "destination"],
            false,
        ),
        tool(
            "write_pdf",
            "Create a plain-text PDF or append text pages to an existing PDF. Latin/WinAnsi text.",
            json!({"path":s("PDF path"),"content":s("Text"),"append":b("Append pages",false)}),
            &["path", "content"],
            false,
        ),
        tool(
            "search_files",
            "Run a synchronous filename or text regex search.",
            json!({"path":s("Root directory"),"pattern":s("Regex"),"content_search":b("Search text instead of names",false),"file_glob":s("Glob filter"),"max_results":n("Maximum matches",100),"case_sensitive":b("Case sensitive",false)}),
            &["path", "pattern"],
            true,
        ),
        tool(
            "start_search",
            "Start background filename or content regex search. Returns a search_id.",
            json!({"path":s("Root directory"),"pattern":s("Regex"),"content_search":b("Search content",false),"file_glob":s("Glob filter"),"max_results":n("Maximum matches",1000),"case_sensitive":b("Case sensitive",false)}),
            &["path", "pattern"],
            true,
        ),
        tool(
            "get_more_search_results",
            "Page through a search session.",
            json!({"search_id":s("Search ID"),"offset":n("First result (0-based)",0),"limit":n("Maximum results",100)}),
            &["search_id"],
            true,
        ),
        tool(
            "list_searches",
            "List background search sessions.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "stop_search",
            "Cancel a background search.",
            json!({"search_id":s("Search ID")}),
            &["search_id"],
            false,
        ),
        tool(
            "shell",
            "Execute a single PowerShell command and wait, max 120 seconds. Use start_process for longer jobs.",
            json!({"command":s("PowerShell command"),"cwd":s("Working directory"),"timeout_seconds":n("Timeout (1-120)",60)}),
            &["command"],
            false,
        ),
        tool(
            "start_process",
            "Start a persistent PowerShell command or executable, including interactive REPL. Returns session ID and PID.",
            json!({"command":s("PowerShell command"),"cwd":s("Working directory"),"wait_ms":n("Initial output wait (0-3000 ms)",500),"terminal":b("Use Windows ConPTY for interactive/TUI programs",false)}),
            &["command"],
            false,
        ),
        tool(
            "interact_with_process",
            "Send text to process stdin; optionally append newline.",
            json!({"session_id":s("Session ID"),"input":s("Text to send"),"newline":b("Append newline",true),"wait_ms":n("Output wait (0-3000 ms)",500)}),
            &["session_id", "input"],
            false,
        ),
        tool(
            "read_process_output",
            "Read merged stdout/stderr by absolute byte offset. Use next_offset to read new output.",
            json!({"session_id":s("Session ID"),"offset":n("Byte offset",0),"limit":n("Maximum bytes",32000),"wait_ms":n("Wait for output up to 3000 ms",0)}),
            &["session_id"],
            true,
        ),
        tool(
            "list_sessions",
            "List persistent process sessions and exit status.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "force_terminate",
            "Terminate a process session, including child processes.",
            json!({"session_id":s("Session ID")}),
            &["session_id"],
            false,
        ),
        tool(
            "list_processes",
            "List Windows processes.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "kill_process",
            "Terminate the specified OS process and its children.",
            json!({"pid":n("Windows PID",0)}),
            &["pid"],
            false,
        ),
        tool(
            "get_config",
            "Read non-secret server configuration and enabled tools.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "get_recent_tool_calls",
            "Get recent tool activity metadata (not other calls' private contents).",
            json!({"limit":n("Number of calls",30)}),
            &[],
            true,
        ),
        tool(
            "get_usage_stats",
            "Get tool call counts, successes, errors and durations.",
            json!({}),
            &[],
            true,
        ),
    ]
}
fn req<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty())
        .ok_or_else(|| anyhow!("Missing {k}"))
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Missing {k}"))
}
fn integer(v: &Value, k: &str, default: u64, min: u64, max: u64) -> Result<u64> {
    let n = if let Some(x) = v.get(k) {
        x.as_u64().ok_or_else(|| anyhow!("Invalid {k}"))?
    } else {
        default
    };
    if !(min..=max).contains(&n) {
        bail!("{k} must be {min}..{max}")
    }
    Ok(n)
}
fn flag(v: &Value, k: &str, default: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(default)
}
fn path(s: &str) -> Result<PathBuf> {
    let p = PathBuf::from(s);
    if !p.is_absolute() {
        bail!("Use an absolute Windows path")
    }
    Ok(p)
}
fn encoding(name: &str) -> Result<&'static encoding_rs::Encoding> {
    if name.is_empty() {
        return Ok(encoding_rs::UTF_8);
    }
    encoding_rs::Encoding::for_label(name.as_bytes())
        .ok_or_else(|| anyhow!("Unsupported encoding: {name}"))
}
fn decode(bytes: &[u8], name: &str) -> Result<String> {
    if name.eq_ignore_ascii_case("base64") {
        return Ok(STANDARD.encode(bytes));
    }
    let enc = encoding(name)?;
    let (out, _, errors) = enc.decode(bytes);
    if errors {
        bail!("File is not valid {name} text; use another encoding or base64")
    }
    Ok(out.into_owned())
}
fn encode(value: &str, name: &str) -> Result<Vec<u8>> {
    if name.eq_ignore_ascii_case("base64") {
        return Ok(STANDARD.decode(value)?);
    }
    if name.eq_ignore_ascii_case("utf-16le") {
        return Ok(value.encode_utf16().flat_map(u16::to_le_bytes).collect());
    }
    let (out, _, errors) = encoding(name)?.encode(value);
    if errors {
        bail!("Text cannot be represented in requested encoding")
    }
    Ok(out.into_owned())
}
fn read_file(
    source: &str,
    start: usize,
    limit: usize,
    enc: &str,
    sheet: &str,
    range: &str,
) -> Result<Value> {
    let content = if source.starts_with("http://") || source.starts_with("https://") {
        let response = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?
            .get(source)
            .send()?
            .error_for_status()?;
        let mime = response
            .headers()
            .get("content-type")
            .and_then(|x| x.to_str().ok())
            .unwrap_or("")
            .split(";")
            .next()
            .unwrap_or("")
            .to_owned();
        let mut bytes = Vec::new();
        response
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 32 * 1024 * 1024 {
            bail!("Response exceeds 32 MiB")
        };
        if enc.is_empty()
            && matches!(
                mime.as_str(),
                "image/png" | "image/jpeg" | "image/gif" | "image/webp"
            )
        {
            return Ok(documents::image_value(source, &bytes, &mime));
        }
        decode(&bytes, enc)?
    } else {
        let p = path(source)?;
        let ext = p
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if enc != "base64" && matches!(ext.as_str(), "xlsx" | "xls" | "xlsb" | "ods") {
            return documents::read_sheet(&p, sheet, range, start as u32, limit as u32);
        }
        if enc.is_empty() {
            if let Some(mime) = documents::image_mime(&p) {
                if fs::metadata(&p)?.len() > 32 * 1024 * 1024 {
                    bail!("Image exceeds 32 MiB")
                }
                return Ok(documents::image_value(source, &fs::read(&p)?, mime));
            }
        }
        if ext == "docx" && enc != "base64" {
            documents::read_docx(&p, enc == "xml")?
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
            && enc != "base64"
        {
            pdf_extract::extract_text(&p)?
        } else {
            if fs::metadata(&p)?.len() > 32 * 1024 * 1024 {
                bail!("File exceeds 32 MiB; use shell for chunked reads")
            }
            decode(&fs::read(&p)?, enc)?
        }
    };
    if enc == "base64" {
        return Ok(json!({"path":source,"encoding":"base64","content":content}));
    }
    let lines = content
        .split_inclusive('\n')
        .skip(start - 1)
        .take(limit)
        .collect::<String>();
    let truncated = lines.chars().count() > 200000;
    let output = lines.chars().take(200000).collect::<String>();
    Ok(json!({"path":source,"start_line":start,"content":output,"truncated":truncated}))
}
fn file_info(p: &Path) -> Result<Value> {
    let m = fs::metadata(p)?;
    let ts = |v: std::io::Result<SystemTime>| {
        v.ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
    };
    Ok(
        json!({"path":p,"type":if m.is_dir(){"directory"}else{"file"},"size":m.len(),"created":ts(m.created()),"modified":ts(m.modified()),"accessed":ts(m.accessed()),"readonly":m.permissions().readonly()}),
    )
}
fn write_pdf(p: &Path, content: &str, append: bool) -> Result<Value> {
    use lopdf::{
        Dictionary, Document, Object, Stream,
        content::{Content, Operation},
    };
    if content.chars().any(|c| c as u32 > 255) {
        bail!(
            "write_pdf accepts Latin/WinAnsi text; use a Unicode font PDF generator via shell for other scripts"
        )
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?
    }
    let mut doc = if append && p.exists() {
        Document::load(p)?
    } else {
        Document::with_version("1.5")
    };
    let pages_id = if append && p.exists() {
        doc.catalog()?.get(b"Pages")?.as_reference()?
    } else {
        let id = doc.new_object_id();
        let catalog = doc.add_object(lopdf::dictionary! {"Type"=>"Catalog","Pages"=>id});
        doc.trailer.set("Root", catalog);
        doc.objects.insert(
            id,
            Object::Dictionary(
                lopdf::dictionary! {"Type"=>"Pages","Kids"=>Vec::<Object>::new(),"Count"=>0},
            ),
        );
        id
    };
    let font=doc.add_object(lopdf::dictionary!{"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica","Encoding"=>"WinAnsiEncoding"});
    let resources = doc.add_object(lopdf::dictionary! {"Font"=>lopdf::dictionary!{"F1"=>font}});
    let wrapped = content
        .lines()
        .flat_map(|ln| {
            let c = ln.chars().collect::<Vec<_>>();
            if c.is_empty() {
                vec![String::new()]
            } else {
                c.chunks(95).map(|l| l.iter().collect::<String>()).collect()
            }
        })
        .collect::<Vec<_>>();
    let lines = if wrapped.is_empty() {
        vec![String::new()]
    } else {
        wrapped
    };
    let mut count = 0;
    for chunk in lines.chunks(52) {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 11.into()]),
            Operation::new("Td", vec![48.into(), 790.into()]),
            Operation::new("TL", vec![14.into()]),
        ];
        for (i, line) in chunk.iter().enumerate() {
            if i > 0 {
                ops.push(Operation::new("T*", vec![]))
            }
            ops.push(Operation::new(
                "Tj",
                vec![Object::string_literal(
                    line.chars().map(|c| c as u8).collect::<Vec<_>>(),
                )],
            ));
        }
        ops.push(Operation::new("ET", vec![]));
        let contents = doc.add_object(Stream::new(
            Dictionary::new(),
            Content { operations: ops }.encode()?,
        ));
        let page=doc.add_object(lopdf::dictionary!{"Type"=>"Page","Parent"=>pages_id,"Resources"=>resources,"MediaBox"=>vec![0.into(),0.into(),595.into(),842.into()],"Contents"=>contents});
        let pages = doc.get_object_mut(pages_id)?.as_dict_mut()?;
        pages.get_mut(b"Kids")?.as_array_mut()?.push(page.into());
        let old = pages.get(b"Count")?.as_i64()?;
        pages.set("Count", old + 1);
        count += 1;
    }
    doc.compress();
    doc.save(p)?;
    Ok(json!({"path":p,"pages_added":count}))
}
pub struct Search {
    root: String,
    pattern: String,
    results: Mutex<Vec<Value>>,
    status: Mutex<String>,
    cancel: AtomicBool,
}
fn search_obj(v: &Value) -> Result<(Arc<Search>, Regex, globset::GlobMatcher, bool, usize)> {
    let root = req(v, "path")?.to_owned();
    if !path(&root)?.is_dir() {
        bail!("Not a directory")
    }
    let pattern = req(v, "pattern")?.to_owned();
    let regex = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!flag(v, "case_sensitive", false))
        .build()?;
    let glob =
        Glob::new(v.get("file_glob").and_then(Value::as_str).unwrap_or("*"))?.compile_matcher();
    let limit = integer(v, "max_results", 1000, 1, 10000)? as usize;
    Ok((
        Arc::new(Search {
            root,
            pattern,
            results: Mutex::new(Vec::new()),
            status: Mutex::new("running".into()),
            cancel: AtomicBool::new(false),
        }),
        regex,
        glob,
        flag(v, "content_search", false),
        limit,
    ))
}
fn search_run(
    q: Arc<Search>,
    regex: Regex,
    glob: globset::GlobMatcher,
    content: bool,
    limit: usize,
) {
    'outer: for e in WalkDir::new(&q.root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !e.file_type().is_dir()
                || !matches!(
                    e.file_name().to_str(),
                    Some(".git" | ".venv" | "node_modules" | "target" | "__pycache__")
                )
        })
        .filter_map(std::result::Result::ok)
    {
        if q.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !e.file_type().is_file() || !glob.is_match(e.file_name()) {
            continue;
        }
        if content {
            if e.metadata().map(|m| m.len() > 10_000_000).unwrap_or(true) {
                continue;
            }
            let file = match fs::File::open(e.path()) {
                Ok(f) => f,
                Err(_) => continue,
            };
            for (i, line) in BufReader::new(file).lines().enumerate() {
                if q.cancel.load(Ordering::Relaxed) {
                    break 'outer;
                }
                let ln = match line {
                    Ok(s) => s,
                    Err(_) => break,
                };
                if regex.is_match(&ln) {
                    let mut r = q.results.lock().unwrap();
                    r.push(json!({"path":e.path(),"line":i+1,"text":ln.chars().take(500).collect::<String>()}));
                    if r.len() >= limit {
                        break 'outer;
                    }
                }
            }
        } else if regex.is_match(&e.file_name().to_string_lossy()) {
            let mut r = q.results.lock().unwrap();
            r.push(json!({"path":e.path()}));
            if r.len() >= limit {
                break;
            }
        }
    }
    *q.status.lock().unwrap() = if q.cancel.load(Ordering::Relaxed) {
        "cancelled"
    } else {
        "completed"
    }
    .into();
}
fn search_page(q: &Search, offset: usize, limit: usize) -> Value {
    let r = q.results.lock().unwrap();
    let start = offset.min(r.len());
    let end = (start + limit).min(r.len());
    json!({"root":q.root,"pattern":q.pattern,"status":*q.status.lock().unwrap(),"total_found":r.len(),"next_offset":end,"results":&r[start..end]})
}
pub struct Output {
    bytes: Vec<u8>,
    base: usize,
}
enum Input {
    Pipe(ChildStdin),
    Terminal(Box<dyn SyncWrite + Send>),
}
pub struct Process {
    id: String,
    pid: u32,
    command: String,
    cwd: PathBuf,
    started: i64,
    terminal: bool,
    status: Mutex<Value>,
    output: Mutex<Output>,
    stdin: tokio::sync::Mutex<Option<Input>>,
}
fn powershell() -> String {
    let p =
        PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into()))
            .join("PowerShell\\7\\pwsh.exe");
    if p.exists() {
        p.to_string_lossy().into_owned()
    } else {
        "powershell.exe".into()
    }
}
pub fn native_command(exe: &str, args: &[&str]) -> Result<String> {
    let o = Command::new(exe)
        .args(args)
        .creation_flags(0x08000000)
        .output()?;
    Ok(if o.status.success() {
        String::from_utf8_lossy(&o.stdout).into_owned()
    } else {
        bail!("{}: {}", exe, String::from_utf8_lossy(&o.stderr))
    })
}
fn append_output(p: &Process, a: &Shared, b: &[u8]) {
    let mut out = p.output.lock().unwrap();
    out.bytes.extend_from_slice(b);
    let overflow = out.bytes.len().saturating_sub(4 * 1024 * 1024);
    if overflow > 0 {
        out.bytes.drain(..overflow);
        out.base += overflow;
    }
    let _ = a.changes.send(());
}
async fn read_pipe<R: AsyncRead + Unpin>(mut pipe: R, p: Arc<Process>, a: Shared) {
    let mut b = [0; 8192];
    while let Ok(n) = pipe.read(&mut b).await {
        if n == 0 {
            break;
        }
        append_output(&p, &a, &b[..n]);
    }
}
fn spawn_terminal(
    a: Shared,
    script: String,
    cwd: PathBuf,
    encoded: String,
) -> Result<Arc<Process>> {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    let pair = native_pty_system().openpty(PtySize {
        rows: 32,
        cols: 120,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let mut cmd = CommandBuilder::new(powershell());
    cmd.args(["-NoLogo", "-NoProfile", "-EncodedCommand", &encoded]);
    cmd.cwd(&cwd);
    let mut child = pair.slave.spawn_command(cmd)?;
    let pid = child
        .process_id()
        .ok_or_else(|| anyhow!("Missing terminal PID"))?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader()?;
    let writer = pair.master.take_writer()?;
    let id = random();
    let p = Arc::new(Process {
        id: id.clone(),
        pid,
        command: script,
        cwd,
        started: ms(),
        terminal: true,
        status: Mutex::new(json!({"state":"running"})),
        output: Mutex::new(Output {
            bytes: Vec::new(),
            base: 0,
        }),
        stdin: tokio::sync::Mutex::new(Some(Input::Terminal(writer))),
    });
    a.processes.lock().unwrap().insert(id, p.clone());
    let event = a.event("process", "terminal", "", &proc_meta(&p));
    let x = p.clone();
    let y = a.clone();
    let r = std::thread::spawn(move || {
        let mut b = [0; 8192];
        let mut tail = Vec::<u8>::new();
        while let Ok(n) = reader.read(&mut b) {
            if n == 0 {
                break;
            }
            append_output(&x, &y, &b[..n]);
            let previous = tail.len();
            tail.extend_from_slice(&b[..n]);
            let queries = tail
                .windows(4)
                .enumerate()
                .filter(|(i, w)| i + 4 > previous && *w == b"\x1b[6n")
                .count();
            if queries > 0 {
                if let Some(Input::Terminal(w)) = x.stdin.blocking_lock().as_mut() {
                    for _ in 0..queries {
                        let _ = w.write_all(b"\x1b[1;1R");
                    }
                    let _ = w.flush();
                }
            }
            tail = tail[tail.len().saturating_sub(3)..].to_vec();
        }
    });
    let x = p.clone();
    std::thread::spawn(move || {
        let result = child.wait();
        x.stdin.blocking_lock().take();
        drop(pair.master);
        let _ = r.join();
        *x.status.lock().unwrap() = match result {
            Ok(v) => json!({"state":"exited","exit_code":v.exit_code()}),
            Err(e) => json!({"state":"error","error":e.to_string()}),
        };
        a.finish(event, "success", &proc_meta(&x));
    });
    Ok(p)
}
async fn spawn(a: Shared, v: &Value, keep: bool) -> Result<Arc<Process>> {
    let script = req(v, "command")?.to_owned();
    let cwd = if string(v, "cwd").is_empty() {
        PathBuf::from(std::env::var("USERPROFILE")?)
    } else {
        path(string(v, "cwd"))?
    };
    let encoded=STANDARD.encode(format!("[Console]::OutputEncoding=[Text.UTF8Encoding]::new(); $OutputEncoding=[Text.UTF8Encoding]::new(); {script}").encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    if keep && flag(v, "terminal", false) {
        return spawn_terminal(a, script, cwd, encoded);
    }
    let mut c = AsyncCommand::new(powershell());
    c.args(["-NoLogo", "-NoProfile", "-EncodedCommand", &encoded])
        .current_dir(&cwd)
        .creation_flags(0x08000000)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let mut child = c.spawn()?;
    let id = random();
    let pid = child.id().ok_or_else(|| anyhow!("Missing process PID"))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let stdin = child.stdin.take();
    let p = Arc::new(Process {
        id: id.clone(),
        pid,
        command: script,
        cwd,
        started: ms(),
        terminal: false,
        status: Mutex::new(json!({"state":"running"})),
        output: Mutex::new(Output {
            bytes: Vec::new(),
            base: 0,
        }),
        stdin: tokio::sync::Mutex::new(stdin.map(Input::Pipe)),
    });
    if !keep {
        p.stdin.lock().await.take();
    }
    a.processes.lock().unwrap().insert(id, p.clone());
    let event = a.event("process", "powershell", "", &proc_meta(&p));
    let x = p.clone();
    let y = a.clone();
    let out = tokio::spawn(read_pipe(stdout, x, y));
    let err = tokio::spawn(read_pipe(stderr, p.clone(), a.clone()));
    let x = p.clone();
    tokio::spawn(async move {
        let result = child.wait().await;
        let _ = out.await;
        let _ = err.await;
        *x.status.lock().unwrap() = match result {
            Ok(s) => json!({"state":"exited","exit_code":s.code()}),
            Err(e) => json!({"state":"error","error":e.to_string()}),
        };
        a.finish(event, "success", &proc_meta(&x));
    });
    Ok(p)
}
fn proc_meta(p: &Process) -> Value {
    json!({"session_id":p.id,"pid":p.pid,"command":p.command,"cwd":p.cwd,"started":p.started,"terminal":p.terminal,"status":*p.status.lock().unwrap()})
}
pub fn sessions(a: &Shared) -> Value {
    json!(
        a.processes
            .lock()
            .unwrap()
            .values()
            .map(|p| proc_meta(p))
            .collect::<Vec<_>>()
    )
}
pub fn proc_page(p: &Process, offset: usize, limit: usize) -> Value {
    let out = p.output.lock().unwrap();
    let start = offset.saturating_sub(out.base).min(out.bytes.len());
    let end = (start + limit).min(out.bytes.len());
    json!({"session_id":p.id,"pid":p.pid,"status":*p.status.lock().unwrap(),"offset":out.base+start,"next_offset":out.base+end,"output":String::from_utf8_lossy(&out.bytes[start..end]),"truncated":offset<out.base})
}
fn get_proc(a: &Shared, v: &Value) -> Result<Arc<Process>> {
    a.processes
        .lock()
        .unwrap()
        .get(req(v, "session_id")?)
        .cloned()
        .ok_or_else(|| anyhow!("Unknown session"))
}
async fn kill(pid: u32) -> Result<Value> {
    if pid == 0 || pid == std::process::id() {
        bail!("Invalid or server PID")
    }
    let out = AsyncCommand::new("taskkill.exe")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(0x08000000)
        .output()
        .await?;
    if !out.status.success() {
        bail!("taskkill failed: {}", String::from_utf8_lossy(&out.stderr))
    }
    Ok(json!({"pid":pid,"terminated":true}))
}
async fn wait_output(p: &Process, offset: usize, wait: u64) {
    let end = tokio::time::Instant::now() + Duration::from_millis(wait);
    while tokio::time::Instant::now() < end {
        let available = {
            let o = p.output.lock().unwrap();
            o.base + o.bytes.len() > offset
        };
        if available || p.status.lock().unwrap()["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}
fn blocking(a: Shared, name: &str, v: Value) -> Result<Value> {
    let src = || req(&v, "path").and_then(path);
    let enc = string(&v, "encoding");
    match name{
        "take_screenshot"=>screenshot::capture(match v.get("display") { None => "all", Some(Value::String(s)) => s.as_str(), _ => bail!("display must be all or primary") }),
        "read_file"=>read_file(req(&v,"path")?,integer(&v,"start_line",1,1,u32::MAX as u64)? as usize,integer(&v,"max_lines",500,1,5000)? as usize,enc,string(&v,"sheet"),string(&v,"range")),
        "read_multiple_files"=>{
            let paths=v["paths"].as_array().ok_or_else(||anyhow!("paths must be array"))?;if paths.len()>30{bail!("Maximum 30 files")}
            let limit=integer(&v,"max_lines",500,1,5000)? as usize;
            Ok(json!(paths.iter().map(|x|{let p=x.as_str().unwrap_or("");read_file(p,1,limit,enc,"","").unwrap_or_else(|e|json!({"path":p,"error":e.to_string()}))}).collect::<Vec<_>>()))
        },
        "write_file"=>{
            use std::io::Write;let p=src()?;if let Some(d)=p.parent(){fs::create_dir_all(d)?}
            let ext=p.extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();if enc!="base64"&&ext=="docx"{return documents::write_docx(&p,text(&v,"content")?,flag(&v,"append",false))}if enc!="base64"&&ext=="xlsx"{return documents::write_sheet(&p,text(&v,"content")?,string(&v,"sheet"),flag(&v,"append",false))}
            let bytes=encode(text(&v,"content")?,enc)?;let mut f=fs::OpenOptions::new().create(true).write(true).append(flag(&v,"append",false)).truncate(!flag(&v,"append",false)).open(&p)?;f.write_all(&bytes)?;Ok(json!({"path":p,"bytes":bytes.len()}))
        },
        "edit_file"=>{
            let p=src()?;let old=req(&v,"old_text")?;let new=text(&v,"new_text")?;let count=integer(&v,"expected_count",1,1,100000)? as usize;
            if p.extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("docx")){if enc!="xml"{bail!("Use encoding=xml for exact DOCX edits")}return documents::edit_docx(&p,old,new,count)}
            let data=decode(&fs::read(&p)?,enc)?;let n=data.matches(old).count();if n!=count{bail!("Expected {count} matches, found {n}; no changes")}
            fs::write(&p,encode(&data.replace(old,new),enc)?)?;Ok(json!({"path":p,"replacements":n}))
        },
        "create_directory"=>{let p=src()?;fs::create_dir_all(&p)?;Ok(json!({"path":p}))},
        "list_directory"=>{
            let p=src()?;if !p.is_dir(){bail!("Not a directory")};let depth=integer(&v,"depth",1,1,8)? as usize;let limit=integer(&v,"max_entries",500,1,5000)? as usize;
            Ok(json!(WalkDir::new(&p).min_depth(1).max_depth(depth).into_iter().filter_map(std::result::Result::ok).take(limit).map(|e|json!({"path":e.path(),"relative":e.path().strip_prefix(&p).unwrap_or(e.path()),"type":if e.file_type().is_dir(){"directory"}else{"file"}})).collect::<Vec<_>>()))
        },
        "get_file_info"=>file_info(&src()?),
        "move_file"=>{let p=path(req(&v,"source")?)?;let d=path(req(&v,"destination")?)?;if d.exists(){bail!("Destination already exists")}fs::rename(&p,&d)?;Ok(json!({"source":p,"destination":d}))},
        "write_pdf"=>write_pdf(&src()?,text(&v,"content")?,flag(&v,"append",false)),
        "search_files"=>{let (q,r,g,c,limit)=search_obj(&v)?;search_run(q.clone(),r,g,c,limit);Ok(search_page(&q,0,limit))},
        "start_search"=>{let (q,r,g,c,limit)=search_obj(&v)?;let id=random();a.searches.lock().unwrap().insert(id.clone(),q.clone());let x=a.clone();std::thread::spawn(move||{search_run(q,r,g,c,limit);let _=x.changes.send(());});Ok(json!({"search_id":id,"status":"running"}))},
        "get_more_search_results"=>{let q=a.searches.lock().unwrap().get(req(&v,"search_id")?).cloned().ok_or_else(||anyhow!("Unknown search"))?;Ok(search_page(&q,integer(&v,"offset",0,0,u32::MAX as u64)? as usize,integer(&v,"limit",100,1,1000)? as usize))},
        "list_searches"=>Ok(json!(a.searches.lock().unwrap().iter().map(|(id,q)|json!({"search_id":id,"path":q.root,"pattern":q.pattern,"found":q.results.lock().unwrap().len(),"status":*q.status.lock().unwrap()})).collect::<Vec<_>>())),
        "stop_search"=>{let q=a.searches.lock().unwrap().get(req(&v,"search_id")?).cloned().ok_or_else(||anyhow!("Unknown search"))?;q.cancel.store(true,Ordering::Relaxed);Ok(json!({"cancel_requested":true}))},
        "list_processes"=>Ok(json!(native_command("tasklist.exe",&["/FO","CSV","/NH"])?)),
        "get_config"=>{let c=a.cfg.lock().unwrap();Ok(json!({"issuer":c.issuer,"disabled":c.disabled,"protocol":VERSION,"process_sessions":true}))},
        "get_recent_tool_calls"=>{let limit=integer(&v,"limit",30,1,200)? as i64;Ok(json!(a.event_list(limit).into_iter().filter(|e|e["kind"]=="tool").map(|mut e|{e.as_object_mut().unwrap().remove("input");e.as_object_mut().unwrap().remove("output");e.as_object_mut().unwrap().remove("client");e}).collect::<Vec<_>>()))},
        "get_usage_stats"=>{let db=a.db.lock().unwrap();let mut q=db.prepare("SELECT name,count(*),sum(status='success'),sum(status='error'),avg(ended-started) FROM events WHERE kind='tool' GROUP BY name")?;let rows=q.query_map([],|r|Ok(json!({"name":r.get::<_,String>(0)?,"calls":r.get::<_,i64>(1)?,"success":r.get::<_,i64>(2)?,"errors":r.get::<_,i64>(3)?,"mean_ms":r.get::<_,Option<f64>>(4)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;Ok(json!(rows))},
        _=>bail!("Unknown tool: {name}")
    }
}
pub async fn call(a: Shared, name: &str, v: Value) -> Result<Value> {
    if !v.is_object() {
        bail!("Arguments must be an object")
    }
    match name {
        "shell" => {
            let timeout = integer(&v, "timeout_seconds", 60, 1, 120)?;
            let p = spawn(a.clone(), &v, false).await?;
            let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout);
            while p.status.lock().unwrap()["state"] == "running" {
                if tokio::time::Instant::now() >= deadline {
                    let _ = kill(p.pid).await;
                    bail!("Command timed out; session {}", p.id)
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Ok(proc_page(&p, 0, 200000))
        }
        "start_process" => {
            let wait = integer(&v, "wait_ms", 500, 0, 3000)?;
            let p = spawn(a, &v, true).await?;
            wait_output(&p, 0, wait).await;
            Ok(proc_page(&p, 0, 32000))
        }
        "interact_with_process" => {
            let p = get_proc(&a, &v)?;
            let offset = {
                let o = p.output.lock().unwrap();
                o.base + o.bytes.len()
            };
            let mut input = text(&v, "input")?.to_owned();
            if flag(&v, "newline", true) {
                input.push(if p.terminal { '\r' } else { '\n' })
            }
            {
                let mut stdin = p.stdin.lock().await;
                let s = stdin.as_mut().ok_or_else(|| anyhow!("No stdin"))?;
                match s {
                    Input::Pipe(s) => {
                        s.write_all(input.as_bytes()).await?;
                        s.flush().await?
                    }
                    Input::Terminal(s) => {
                        s.write_all(input.as_bytes())?;
                        s.flush()?
                    }
                }
            }
            wait_output(&p, offset, integer(&v, "wait_ms", 500, 0, 3000)?).await;
            Ok(proc_page(&p, offset, 32000))
        }
        "read_process_output" => {
            let p = get_proc(&a, &v)?;
            let offset = integer(&v, "offset", 0, 0, u64::MAX)? as usize;
            let limit = integer(&v, "limit", 32000, 1, 200000)? as usize;
            wait_output(&p, offset, integer(&v, "wait_ms", 0, 0, 3000)?).await;
            Ok(proc_page(&p, offset, limit))
        }
        "list_sessions" => Ok(sessions(&a)),
        "force_terminate" => {
            let p = get_proc(&a, &v)?;
            if p.status.lock().unwrap()["state"] != "running" {
                return Ok(proc_meta(&p));
            }
            kill(p.pid).await
        }
        "kill_process" => kill(integer(&v, "pid", 0, 1, u32::MAX as u64)? as u32).await,
        _ => {
            let name = name.to_owned();
            tokio::task::spawn_blocking(move || blocking(a, &name, v)).await?
        }
    }
}
