use crate::common::*;
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use subtle::ConstantTimeEq;
#[derive(Clone)]
pub struct Offer {
    pub key: String,
    pub version: String,
    pub request: String,
    created: Instant,
}
impl Offer {
    pub fn current(&self) -> bool {
        self.created.elapsed().as_secs() < 180
    }
}
pub type Record = Arc<dyn Fn(Offer, String) -> bool + Send + Sync>;
struct Board {
    rows: Vec<V>,
    offers: HashMap<String, Offer>,
    updated: Instant,
    record: Option<Record>,
    auth: String,
    html: String,
}
fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
impl Board {
    fn new(password: &str, record: Option<Record>) -> Self {
        Self {
            rows: vec![],
            offers: HashMap::new(),
            updated: Instant::now(),
            record,
            auth: format!("Basic {}", STANDARD.encode(format!("dot:{password}"))),
            html: String::new(),
        }
    }
    fn update(&mut self, projects: &[V], books: &V, updated: Instant) {
        let mut rows = vec![];
        let mut offers = HashMap::new();
        let mut html = format!(
            "{}<p>Updated {} · <a href=\"/\">Refresh</a></p></header>",
            include_str!("phone.html"),
            chrono::Local::now().format("%H:%M:%S %Z")
        );
        let research=pairs(books).filter(|(k,_)|k.starts_with("research_")).map(|(k,b)|json!({"name":b["title"].as_str().unwrap_or("Research"),"id":k,"version":k}));
        for p in projects.iter().cloned().chain(research) {
            let k = s(&p["id"]);
            let b = &books[k];
            let chats = list(&b["sessions"]);
            let req = s(&b["meta"]["request"]);
            let version = s(&p["version"]);
            let name = s(&p["name"]);
            let changed = p["total"].as_u64().unwrap_or(0);
            let running = chats
                .iter()
                .flat_map(|c| list(&c["messages"]))
                .filter(|m| m["status"] == "pending")
                .count();
            let unread = chats.iter().filter(|c| c["unread"] == true).count();
            let state = if !s(&p["error"]).is_empty() {
                "Unavailable"
            } else if p["conflicts"].as_u64().unwrap_or(0) > 0 {
                "Conflict"
            } else if !req.is_empty() {
                "Approval needed"
            } else if chats.iter().any(|c| c["unreadFailure"] == true) {
                "Review failed"
            } else if k.starts_with("research_") {
                "Research"
            } else if changed > 0 {
                "Changed"
            } else {
                "Clean"
            };
            let mut row = json!({"name":name,"state":state,"changed":changed,"running":running,"unread":unread});
            if self.record.is_some() && state == "Approval needed" && !version.is_empty() {
                let (ticket, offer) = self
                    .offers
                    .iter()
                    .find(|(_, o)| {
                        o.key == k && o.request == req && o.version == version && o.current()
                    })
                    .map(|(t, o)| (t.clone(), o.clone()))
                    .unwrap_or_else(|| {
                        (
                            token() + &token(),
                            Offer {
                                key: k.into(),
                                version: version.into(),
                                request: req.into(),
                                created: Instant::now(),
                            },
                        )
                    });
                row["ticket"] = json!(ticket);
                row["request"] = json!(req);
                offers.insert(ticket, offer);
            }
            html+=&format!("<article><strong>{}</strong><small>{state} · {changed} changed</small><p>{running} running · {unread} unread</p></article>",escape(name));
            rows.push(row);
        }
        self.html = html + "</html>";
        self.updated = updated;
        self.offers = offers;
        self.rows = rows;
    }
    fn stale(&self) -> bool {
        self.updated.elapsed().as_secs() >= 24
    }
    fn snapshot(&self) -> V {
        let mut rows = self.rows.clone();
        for r in &mut rows {
            if self.stale() || !self.offers.get(s(&r["ticket"])).is_some_and(Offer::current) {
                for k in ["request", "ticket"] {
                    r.as_object_mut().unwrap().remove(k);
                }
            }
        }
        json!({"stale":self.stale(),"projects":rows,"decisions":self.record.is_some()})
    }
    fn take(&mut self, v: &V) -> Result<(Record, Offer, String), u16> {
        let record = self.record.clone().ok_or(403u16)?;
        let choice = s(&v["choice"]);
        if pairs(v).count() != 2
            || !matches!(choice, "Approve" | "Decline")
            || !v["ticket"].is_string()
        {
            return Err(400);
        }
        let o = self.offers.remove(s(&v["ticket"])).ok_or(409u16)?;
        if self.stale() || !o.current() {
            return Err(409);
        }
        Ok((record, o, choice.into()))
    }
}
type Shared = Arc<Mutex<Board>>;
async fn handle(
    State(shared): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let reply = |code: u16, body: String| {
        let kind = if uri == "/" {
            "text/html; charset=utf-8"
        } else {
            "application/json; charset=utf-8"
        };
        let mut r=(StatusCode::from_u16(code).unwrap(),[("content-type",kind),("cache-control","no-store"),("x-content-type-options","nosniff"),("referrer-policy","no-referrer"),("content-security-policy","default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'")],body).into_response();
        if code == 401 {
            r.headers_mut().insert(
                "www-authenticate",
                "Basic realm=\"ArimaOps\"".parse().unwrap(),
            );
        }
        r
    };
    let action = {
        let mut board = shared.lock().unwrap();
        let header = |key: &str| headers.get(key).and_then(|v| v.to_str().ok()).unwrap_or("");
        if !bool::from(
            header("authorization")
                .as_bytes()
                .ct_eq(board.auth.as_bytes()),
        ) {
            return reply(401, String::new());
        }
        if method == Method::GET && uri == "/" {
            return reply(
                200,
                if board.stale() {
                    board.html.replace(
                        "</header>",
                        "</header><p>Update overdue. Last known status only.</p>",
                    )
                } else {
                    board.html.clone()
                },
            );
        }
        if method == Method::GET && uri == "/v1/board" {
            return reply(200, board.snapshot().to_string());
        }
        if method != Method::POST || uri != "/v1/decision" {
            return reply(404, String::new());
        }
        if headers.contains_key("origin")
            || header("x-arima-action") != "decision"
            || header("content-type").split(';').next() != Some("application/json")
        {
            return reply(403, String::new());
        }
        if headers.contains_key("transfer-encoding") || body.len() > 1024 {
            return reply(400, String::new());
        }
        let Ok(v) = crate::checks::strict(&utf8(&body)) else {
            return reply(400, String::new());
        };
        board.take(&v)
    };
    let status = match action {
        Err(status) => status,
        Ok((record, o, c)) => match tokio::task::spawn_blocking(move || record(o, c)).await {
            Ok(true) => 200,
            Ok(false) => 409,
            Err(_) => 503,
        },
    };
    reply(status, json!({"recorded":status==200}).to_string())
}
pub struct Phone {
    #[cfg(test)]
    pub port: u16,
    board: Shared,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<thread::JoinHandle<()>>,
    pub mode: &'static str,
}
impl Phone {
    pub fn start(port: u16, password: &str, record: Option<Record>) -> Result<Self> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        #[cfg(test)]
        let port = listener.local_addr()?.port();
        let mode = if record.is_some() {
            "decisions"
        } else {
            "status"
        };
        let board = Arc::new(Mutex::new(Board::new(password, record)));
        let app = Router::new()
            .fallback(handle)
            .layer(DefaultBodyLimit::max(4096))
            .with_state(board.clone());
        let (tx, rx) = tokio::sync::oneshot::channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let thread = thread::spawn(move || {
            runtime.block_on(async move {
                let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
                    return;
                };
                let server = axum::serve(listener, app);
                use std::future::IntoFuture;
                tokio::select! {_ = server.into_future()=>{},_ = rx=>{}}
            });
            runtime.shutdown_background()
        });
        Ok(Self {
            #[cfg(test)]
            port,
            mode,
            board,
            shutdown: Some(tx),
            thread: Some(thread),
        })
    }
    pub fn update(&self, rows: &[V], books: &V, at: Instant) {
        self.board.lock().unwrap().update(rows, books, at)
    }
}
impl Drop for Phone {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
#[test]
fn decisions() {
    let mut b = Board::new("pw", Some(Arc::new(|_, _| true)));
    let books =
        json!({"research_a":{"title":"<Atlas>","meta":{"request":"Approve?"},"draft":"private"}});
    b.update(&[], &books, Instant::now());
    assert!(b.html.contains("&lt;Atlas&gt;"));
    assert!(!b.html.contains("Approve?"));
    let v = b.snapshot();
    assert!(!v.to_string().contains("private"));
    let q = json!({"ticket":v["projects"][0]["ticket"],"choice":"Approve"});
    assert!(b.take(&q).is_ok());
    assert_eq!(b.take(&q).err(), Some(409));
    b.update(&[], &books, Instant::now() - Duration::from_secs(25));
    assert!(b.snapshot()["projects"][0].get("ticket").is_none());
}

#[tokio::test]
async fn decision_transport() -> Result<()> {
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use tower::ServiceExt;
    let recorded = Stop::default();
    let old = recorded.clone();
    let mut board = Board::new(
        "fixture",
        Some(Arc::new(move |offer, choice| {
            assert_eq!(choice, "Approve");
            assert_eq!(offer.request, "Go?");
            !old.swap(true, Ordering::AcqRel)
        })),
    );
    board.update(
        &[json!({"id":"repo","name":"Atlas","version":"abc","total":3})],
        &json!({"repo":{"meta":{"request":"Go?"},"notes":[{"text":"secret"}]}}),
        Instant::now(),
    );
    let auth = board.auth.clone();
    let router = Router::new()
        .fallback(handle)
        .with_state(Arc::new(Mutex::new(board)));
    let get = |key: &str| {
        router.clone().oneshot(
            Request::get("/v1/board")
                .header("authorization", key)
                .body(Body::empty())
                .unwrap(),
        )
    };
    assert_eq!(get("Basic wrong").await?.status(), 401);
    let result = to_bytes(get(&auth).await?.into_body(), 8192).await?;
    assert!(!utf8(&result).contains("secret"));
    let ticket = &serde_json::from_slice::<V>(&result)?["projects"][0]["ticket"];
    assert!(ticket.is_string());
    let post = |origin: bool, choice: &str| {
        let mut req = Request::post("/v1/decision")
            .header("authorization", &auth)
            .header("x-arima-action", "decision")
            .header("content-type", "application/json");
        if origin {
            req = req.header("origin", "https://example.invalid")
        }
        router.clone().oneshot(
            req.body(Body::from(
                json!({"ticket":ticket,"choice":choice}).to_string(),
            ))
            .unwrap(),
        )
    };
    assert_eq!(post(true, "Approve").await?.status(), 403);
    assert_eq!(post(false, "run").await?.status(), 400);
    let (a, b) = tokio::join!(post(false, "Approve"), post(false, "Approve"));
    let mut codes = [a?.status().as_u16(), b?.status().as_u16()];
    codes.sort();
    assert_eq!(codes, [200, 409]);
    assert!(recorded.load(Ordering::Acquire));
    Ok(())
}
