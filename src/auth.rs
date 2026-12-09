use super::*;
use axum::{
    extract::{Form, Query},
    http::header,
    response::Redirect,
};
use base64::engine::general_purpose::STANDARD;
use rusqlite::OptionalExtension;
use url::Url;
const CALLBACKS: [&str; 3] = [
    "oauth-redirect.googleusercontent.com",
    "oauth-redirect-sandbox.googleusercontent.com",
    "oauth-redirect-test.googleusercontent.com",
];
fn allowed_redirect(s: &str) -> bool {
    Url::parse(s).ok().is_some_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| CALLBACKS.contains(&h))
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.fragment().is_none()
            && {
                let p = u.path().split('/').collect::<Vec<_>>();
                p.len() == 3 && matches!(p[1], "r" | "a") && !p[2].is_empty()
            }
    })
}
fn err(code: &str, status: StatusCode, desc: &str) -> Response {
    (
        status,
        [("cache-control", "no-store")],
        Json(json!({"error":code,"error_description":desc})),
    )
        .into_response()
}
fn bad(code: &str, desc: &str) -> Response {
    err(code, StatusCode::BAD_REQUEST, desc)
}
fn param<'a>(p: &'a HashMap<String, String>, k: &str) -> &'a str {
    p.get(k).map(String::as_str).unwrap_or("")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
#[derive(Serialize, Deserialize)]
struct Grant {
    client: String,
    redirect: String,
    challenge: String,
    state: Option<String>,
}
#[derive(Clone)]
struct Client {
    id: String,
    secret: Option<String>,
    method: String,
    redirects: Vec<String>,
}
fn client(a: &Shared, id: &str) -> Option<Client> {
    a.db.lock()
        .unwrap()
        .query_row(
            "SELECT id,secret,method,redirects FROM clients WHERE id=?",
            [id],
            |r| {
                Ok(Client {
                    id: r.get(0)?,
                    secret: r.get(1)?,
                    method: r.get(2)?,
                    redirects: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                })
            },
        )
        .optional()
        .ok()
        .flatten()
}
async fn metadata(State(a): State<Shared>) -> Json<Value> {
    let i = a.issuer();
    Json(
        json!({"issuer":i,"authorization_endpoint":format!("{i}/authorize"),"token_endpoint":format!("{i}/token"),"registration_endpoint":format!("{i}/register"),"revocation_endpoint":format!("{i}/revoke"),"response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],"code_challenge_methods_supported":["S256"],"token_endpoint_auth_methods_supported":["none","client_secret_basic","client_secret_post"],"revocation_endpoint_auth_methods_supported":["none","client_secret_basic","client_secret_post"],"scopes_supported":["mcp"]}),
    )
}
async fn resource(State(a): State<Shared>) -> Json<Value> {
    Json(
        json!({"resource":a.resource(),"authorization_servers":[a.issuer()],"scopes_supported":["mcp"],"bearer_methods_supported":["header"],"resource_name":"Computer MCP"}),
    )
}
async fn register(State(a): State<Shared>, Json(v): Json<Value>) -> Response {
    let redirects = match v.get("redirect_uris").and_then(Value::as_array) {
        Some(xs)
            if !xs.is_empty() && xs.iter().all(|x| x.as_str().is_some_and(allowed_redirect)) =>
        {
            xs.clone()
        }
        _ => {
            return bad(
                "invalid_redirect_uri",
                "Only Google HTTPS OAuth callback URLs are allowed.",
            );
        }
    };
    let method = v
        .get("token_endpoint_auth_method")
        .and_then(Value::as_str)
        .unwrap_or("client_secret_basic");
    if !matches!(
        method,
        "none" | "client_secret_basic" | "client_secret_post"
    ) {
        return bad(
            "invalid_client_metadata",
            "Unsupported token endpoint authentication",
        );
    }
    if v.get("response_types")
        .is_some_and(|v| v != &json!(["code"]))
    {
        return bad(
            "invalid_client_metadata",
            "Only authorization code is supported",
        );
    }
    if let Some(g) = v.get("grant_types") {
        if !g.as_array().is_some_and(|x| {
            x.contains(&json!("authorization_code"))
                && x.iter()
                    .all(|g| matches!(g.as_str(), Some("authorization_code" | "refresh_token")))
        }) {
            return bad("invalid_client_metadata", "Unsupported grant");
        }
    }
    let id = random();
    let secret = (method != "none").then(random);
    if a.db
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO clients VALUES(?,?,?,?)",
            params![
                id,
                secret.as_deref().map(digest),
                method,
                json!(redirects).to_string()
            ],
        )
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let mut r = json!({"client_id":id,"client_id_issued_at":now(),"redirect_uris":redirects,"token_endpoint_auth_method":method,"grant_types":["authorization_code","refresh_token"],"response_types":["code"],"scope":"mcp"});
    if let Some(s) = secret {
        r["client_secret"] = json!(s);
        r["client_secret_expires_at"] = json!(0)
    }
    let e = a.event(
        "auth",
        "register",
        &id,
        &json!({"method":method,"redirect_uris":redirects}),
    );
    a.finish(e, "success", &json!({}));
    (
        StatusCode::CREATED,
        [("cache-control", "no-store")],
        Json(r),
    )
        .into_response()
}
fn consent(nonce: &str, message: &str) -> Response {
    let html = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Authorize Computer MCP</title><style>body{{font:14px system-ui;background:#151517;color:#f9fafb;max-width:480px;margin:12vh auto;padding:24px}}h1{{font-size:22px}}input,button{{font:inherit;border-radius:12px;padding:10px;margin:8px 0;border:.5px solid #81858c;background:#232324;color:#f9fafb}}input{{width:100%;box-sizing:border-box}}button{{background:#f9fafb;color:#0f1115;cursor:pointer}}</style><h1>Authorize Computer MCP</h1><p>This client will be able to read and modify your files and execute commands as your Windows user. Only authorize a connection you initiated.</p><p>{}</p><form method="post" action="/authorize"><input type="hidden" name="nonce" value="{}"><label>Passphrase<input type="password" name="passphrase" required autocomplete="off" autofocus></label><button>Authorize</button></form></html>"#,
        escape(message),
        escape(nonce)
    );
    ([
        (header::CONTENT_SECURITY_POLICY,"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'".to_owned()),
        (header::CACHE_CONTROL,"no-store".into()),(header::REFERRER_POLICY,"no-referrer".into()),
        (header::SET_COOKIE,format!("oauth_consent={nonce}; Max-Age=300; Path=/authorize; Secure; HttpOnly; SameSite=Lax")),
    ],Html(html)).into_response()
}
fn valid_pkce(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}
async fn authorize_get(
    State(a): State<Shared>,
    Query(p): Query<HashMap<String, String>>,
) -> Response {
    let c = match client(&a, param(&p, "client_id")) {
        Some(c) => c,
        None => return bad("invalid_request", "Unknown client"),
    };
    let redirect = param(&p, "redirect_uri");
    if !allowed_redirect(redirect) || !c.redirects.iter().any(|s| s == redirect) {
        return bad("invalid_request", "Redirect URI mismatch");
    }
    let challenge = param(&p, "code_challenge");
    if param(&p, "response_type") != "code"
        || param(&p, "code_challenge_method") != "S256"
        || challenge.len() != 43
        || !challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return bad("invalid_request", "PKCE S256 required");
    }
    if p.get("resource").is_some_and(|s| s != &a.resource())
        || p.get("scope").is_some_and(|s| !s.is_empty() && s != "mcp")
    {
        return bad("invalid_request", "Invalid resource or scope");
    }
    let nonce = random();
    let grant = Grant {
        client: c.id,
        redirect: redirect.into(),
        challenge: challenge.into(),
        state: p.get("state").cloned(),
    };
    let db = a.db.lock().unwrap();
    let _ = db.execute("DELETE FROM pending WHERE expires<=?", [now()]);
    if db
        .execute(
            "INSERT INTO pending VALUES(?,?,?)",
            params![
                digest(&nonce),
                serde_json::to_string(&grant).unwrap(),
                now() + 300
            ],
        )
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    consent(&nonce, "")
}
async fn authorize_post(
    State(a): State<Shared>,
    h: HeaderMap,
    Form(p): Form<HashMap<String, String>>,
) -> Response {
    let origin = h.get("origin").and_then(|v| v.to_str().ok());
    if origin.is_some_and(|v| v != "null" && v != a.issuer()) {
        return err(
            "invalid_request",
            StatusCode::FORBIDDEN,
            "Cross-origin consent rejected",
        );
    }
    let nonce = param(&p, "nonce");
    let cookie = h
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .find_map(|s| s.trim().strip_prefix("oauth_consent="))
        .unwrap_or("");
    if nonce.is_empty() || !eq(nonce, cookie) {
        return err(
            "invalid_request",
            StatusCode::FORBIDDEN,
            "Reopen authorization page",
        );
    }
    let key = digest(nonce);
    let db = a.db.lock().unwrap();
    let raw = db
        .query_row(
            "SELECT payload FROM pending WHERE id=? AND expires>?",
            params![key, now()],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten();
    let raw = match raw {
        Some(v) => v,
        None => return bad("invalid_request", "Authorization request expired"),
    };
    if !eq(
        &digest(param(&p, "passphrase")),
        &digest(&a.cfg.lock().unwrap().passphrase),
    ) {
        return consent(nonce, "Incorrect passphrase.");
    }
    let grant: Grant = serde_json::from_str(&raw).unwrap();
    let code = random();
    let _ = db.execute("DELETE FROM pending WHERE id=?", [key]);
    let _ = db.execute("DELETE FROM codes WHERE expires<=?", [now()]);
    if db
        .execute(
            "INSERT INTO codes VALUES(?,?,?)",
            params![digest(&code), raw, now() + 120],
        )
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    drop(db);
    let mut u = Url::parse(&grant.redirect).unwrap();
    u.query_pairs_mut().append_pair("code", &code);
    if let Some(state) = grant.state {
        u.query_pairs_mut().append_pair("state", &state);
    }
    let e = a.event("auth", "authorize", &grant.client, &json!({}));
    a.finish(e, "success", &json!({}));
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (
                header::SET_COOKIE,
                "oauth_consent=; Max-Age=0; Path=/authorize; Secure; HttpOnly; SameSite=Lax",
            ),
        ],
        Redirect::to(u.as_str()),
    )
        .into_response()
}
fn authenticate(a: &Shared, h: &HeaderMap, p: &HashMap<String, String>) -> Option<Client> {
    let (id, secret, method) = if let Some(b) = h.get("authorization").and_then(|v| v.to_str().ok())
    {
        let b = b
            .strip_prefix("Basic ")
            .or_else(|| b.strip_prefix("basic "))?;
        if p.contains_key("client_secret") {
            return None;
        }
        let raw = String::from_utf8(STANDARD.decode(b).ok()?).ok()?;
        let (id, secret) = raw.split_once(':')?;
        let decode = |s: &str| {
            url::form_urlencoded::parse(format!("x={s}").as_bytes())
                .next()
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default()
        };
        let id = decode(id);
        if p.get("client_id").is_some_and(|x| x != &id) {
            return None;
        }
        (id, decode(secret), "client_secret_basic")
    } else {
        (
            param(p, "client_id").to_owned(),
            param(p, "client_secret").to_owned(),
            if p.contains_key("client_secret") {
                "client_secret_post"
            } else {
                "none"
            },
        )
    };
    let c = client(a, &id)?;
    if c.method != method {
        return None;
    }
    if method != "none" && !c.secret.as_ref().is_some_and(|s| eq(s, &digest(&secret))) {
        return None;
    }
    Some(c)
}
async fn token(
    State(a): State<Shared>,
    h: HeaderMap,
    Form(p): Form<HashMap<String, String>>,
) -> Response {
    let c = match authenticate(&a, &h, &p) {
        Some(c) => c,
        None => {
            return err(
                "invalid_client",
                StatusCode::UNAUTHORIZED,
                "Client authentication failed",
            );
        }
    };
    if p.get("resource").is_some_and(|s| s != &a.resource())
        || p.get("scope").is_some_and(|s| !s.is_empty() && s != "mcp")
    {
        return bad("invalid_target", "Resource mismatch");
    }
    let grant_type = param(&p, "grant_type");
    let mut db = a.db.lock().unwrap();
    let tx = match db.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if grant_type == "authorization_code" {
        let key = digest(param(&p, "code"));
        let raw = tx
            .query_row(
                "SELECT payload FROM codes WHERE id=? AND expires>?",
                params![key, now()],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten();
        let grant: Grant = match raw.and_then(|r| serde_json::from_str(&r).ok()) {
            Some(g) => g,
            None => return bad("invalid_grant", "Invalid or expired code"),
        };
        let verifier = param(&p, "code_verifier");
        if !valid_pkce(verifier, 43, 128)
            || grant.client != c.id
            || grant.redirect != param(&p, "redirect_uri")
            || !eq(
                &grant.challenge,
                &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
            )
        {
            return bad("invalid_grant", "PKCE or grant mismatch");
        }
        if tx.execute("DELETE FROM codes WHERE id=?", [key]).is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    } else if grant_type == "refresh_token" {
        let key = digest(param(&p, "refresh_token"));
        if tx
            .execute(
                "DELETE FROM refresh WHERE id=? AND client=? AND expires>?",
                params![key, c.id, now()],
            )
            .ok()
            != Some(1)
        {
            return bad("invalid_grant", "Invalid or expired refresh token");
        }
    } else {
        return bad("unsupported_grant_type", "Unsupported grant");
    }
    let access = random();
    let refresh = random();
    let _ = tx.execute("DELETE FROM access WHERE expires<=?", [now()]);
    let _ = tx.execute("DELETE FROM refresh WHERE expires<=?", [now()]);
    if tx
        .execute(
            "INSERT INTO access VALUES(?,?,?)",
            params![digest(&access), c.id, now() + 3600],
        )
        .is_err()
        || tx
            .execute(
                "INSERT INTO refresh VALUES(?,?,?)",
                params![digest(&refresh), c.id, now() + 90 * 86400],
            )
            .is_err()
        || tx.commit().is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    drop(db);
    let e = a.event("auth", grant_type, &c.id, &json!({}));
    a.finish(e, "success", &json!({}));
    ([("cache-control","no-store"),("pragma","no-cache")],Json(json!({"access_token":access,"refresh_token":refresh,"token_type":"Bearer","expires_in":3600,"scope":"mcp"}))).into_response()
}
async fn revoke(
    State(a): State<Shared>,
    h: HeaderMap,
    Form(p): Form<HashMap<String, String>>,
) -> Response {
    let c = match authenticate(&a, &h, &p) {
        Some(c) => c,
        None => {
            return err(
                "invalid_client",
                StatusCode::UNAUTHORIZED,
                "Client authentication failed",
            );
        }
    };
    let db = a.db.lock().unwrap();
    let key = digest(param(&p, "token"));
    for table in ["access", "refresh"] {
        let _ = db.execute(
            &format!("DELETE FROM {table} WHERE id=? AND client=?"),
            params![key, c.id],
        );
    }
    StatusCode::OK.into_response()
}
pub fn bearer(a: &Shared, h: &HeaderMap) -> Option<String> {
    let token = h
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    a.db.lock()
        .unwrap()
        .query_row(
            "SELECT client FROM access WHERE id=? AND expires>?",
            params![digest(token), now()],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
}
pub fn challenge(a: &Shared) -> Response {
    (StatusCode::UNAUTHORIZED,[(header::WWW_AUTHENTICATE,format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", scope=\"mcp\"",a.issuer()))],Json(json!({"error":"invalid_token"}))).into_response()
}
pub fn router() -> Router<Shared> {
    Router::new()
        .route("/.well-known/oauth-authorization-server", get(metadata))
        .route("/.well-known/oauth-protected-resource", get(resource))
        .route("/.well-known/oauth-protected-resource/mcp", get(resource))
        .route("/register", post(register))
        .route("/authorize", get(authorize_get).post(authorize_post))
        .route("/token", post(token))
        .route("/revoke", post(revoke))
}
