use crate::{
    bridge::{self, Client, Native},
    common::*,
};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{
        sse::{Event, KeepAlive},
        Html, IntoResponse, Response, Sse,
    },
    Router,
};
use std::{convert::Infallible, sync::mpsc, time::Instant};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
type Dialogs = Arc<Mutex<HashMap<String, mpsc::Sender<V>>>>;
type PageCache = Arc<Mutex<Option<(Instant, String)>>>;
const PAGE_CACHE_TTL: Duration = Duration::from_millis(1500);
#[derive(Clone)]
struct App {
    client: Client,
    port: u16,
    state: PathBuf,
    events: broadcast::Sender<Arc<V>>,
    dialogs: Dialogs,
    page_cache: PageCache,
}
fn setup(
    state: &Path,
    roots: &[PathBuf],
    port: u16,
    dot: bool,
    phone: &'static str,
) -> Result<App> {
    let dialogs = Dialogs::default();
    let page_cache = PageCache::default();
    let (events, _) = broadcast::channel(256);
    let out = events.clone();
    let cache_clear = page_cache.clone();
    let send: Emit = Arc::new(move |event| {
        *cache_clear.lock().unwrap() = None;
        let _ = out.send(Arc::new(event));
    });
    let emit = send.clone();
    let pending = dialogs.clone();
    let host = Arc::new(move |req: Native| match req {
        Native::Dialog(mut v) => {
            let (tx, rx) = mpsc::channel();
            let id = token();
            pending.lock().unwrap().insert(id.clone(), tx);
            merge(&mut v, json!({"type":"host-dialog","dialog":id}));
            emit(v);
            let result = rx.recv_timeout(Duration::from_secs(300));
            pending.lock().unwrap().remove(&id);
            result.context("Dialog expired.")
        }
        Native::Hide => Ok(V::Null),
        Native::Preview(_) => bail!("Preview needs the desktop window."),
        Native::Page { run, file, .. } => {
            emit(json!({"type":"open","url":format!("/preview/{run}/{file}")}));
            Ok(V::Null)
        }
        _ => bail!("Terminals need the desktop window."),
    });
    let client = bridge::start(state, roots, send, host, dot, phone)?;
    Ok(App {
        client,
        port,
        state: state.into(),
        events,
        dialogs,
        page_cache,
    })
}
fn local(headers: &HeaderMap, port: u16) -> bool {
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let get = |key: &str| headers.get(key).and_then(|v| v.to_str().ok()).unwrap_or("");
    hosts.iter().any(|h| h == get("host"))
        && (!headers.contains_key("origin")
            || hosts.iter().any(|h| format!("http://{h}") == get("origin")))
        && headers.get_all("host").iter().count() == 1
        && headers.get_all("origin").iter().count() <= 1
}
async fn handle(
    State(app): State<App>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !local(&headers, app.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if method == Method::GET && uri == "/events" {
        let stream = BroadcastStream::new(app.events.subscribe()).map(|result| {
            let data = match result {
                Ok(v) => v.to_string(),
                Err(_) => {
                    json!({"type":"stale","message":"Reload to receive current workspace data."})
                        .to_string()
                }
            };
            Ok::<_, Infallible>(Event::default().data(data))
        });
        return Sse::new(stream)
            .keep_alive(
                KeepAlive::new()
                    .interval(Duration::from_secs(10))
                    .text("idle"),
            )
            .into_response();
    }
    if let Some(rest) = uri
        .path()
        .strip_prefix("/preview/")
        .filter(|_| method == Method::GET)
    {
        return preview(&app.state, rest);
    }
    if method == Method::GET && uri == "/" {
        let headers_ok = [
            ("cache-control", "no-store"),
            ("x-frame-options", "DENY"),
            ("x-content-type-options", "nosniff"),
        ];
        if let Some((at, page)) = app.page_cache.lock().unwrap().clone() {
            if at.elapsed() < PAGE_CACHE_TTL {
                return (headers_ok, Html(page)).into_response();
            }
        }
        let cache = app.page_cache.clone();
        return match tokio::task::spawn_blocking(move || app.client.seed()).await {
            Ok(Ok(seed)) => {
                let page = bridge::html(&seed)
                    .replacen("connect-src 'none'", "connect-src 'self'", 1)
                    .replacen(
                        "</head>",
                        concat!(include_str!("browser.html"), "</head>"),
                        1,
                    );
                *cache.lock().unwrap() = Some((Instant::now(), page.clone()));
                (headers_ok, Html(page)).into_response()
            }
            _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    if method == Method::POST {
        *app.page_cache.lock().unwrap() = None;
        if !headers
            .get("content-type")
            .is_some_and(|t| t == "application/json")
            || body.len() > 9_000_000
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        let Ok(v) = serde_json::from_slice::<V>(&body) else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        if !v.is_object() {
            return StatusCode::BAD_REQUEST.into_response();
        }
        if uri == "/packet" {
            app.client.packet(v);
            return StatusCode::NO_CONTENT.into_response();
        }
        if uri == "/dialog" {
            if let Some(tx) = app.dialogs.lock().unwrap().remove(s(&v["id"])) {
                let _ = tx.send(v);
                return StatusCode::NO_CONTENT.into_response();
            }
        }
    }
    StatusCode::NOT_FOUND.into_response()
}
/// A file from a task's copy, served as a sandboxed page: its scripts run in an opaque origin,
/// so they can't call this server's workspace endpoints.
fn preview(state: &Path, rest: &str) -> Response {
    let (run, file) = rest.split_once('/').unwrap_or((rest, ""));
    let Ok((_, path)) = crate::runs::page(state, run, file) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = match path.extension().and_then(|x| x.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    match fs::read(&path) {
        Ok(body) => (
            [
                ("content-type", kind),
                ("cache-control", "no-store"),
                ("x-content-type-options", "nosniff"),
                ("referrer-policy", "no-referrer"),
                (
                    "content-security-policy",
                    "sandbox allow-scripts; connect-src 'none'; form-action 'none'",
                ),
            ],
            body,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
fn router(app: App) -> Router {
    Router::new()
        .fallback(handle)
        .layer(DefaultBodyLimit::max(9_000_001))
        .with_state(app)
}
pub fn run(
    state: &Path,
    roots: &[PathBuf],
    port: u16,
    dot: bool,
    phone: &'static str,
) -> Result<()> {
    let stop = crate::signals()?;
    let state = std::path::absolute(state)?;
    ensure!(
        !state
            .components()
            .any(|x| x == std::path::Component::ParentDir)
            && !state.starts_with(home().join(".local/state/arimaops-desk")),
        "Choose a separate test state folder."
    );
    crate::workspace::no_links(&state)?;
    let _guard = crate::lock(&state, None)?;
    let app = setup(&state, roots, port, dot, phone)?;
    let client = app.client.clone();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let dialogs = app.dialogs.clone();
    let result = rt.block_on(async move {
        use std::future::IntoFuture;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .context("Cannot bind the local browser test server")?;
        println!(
            "ArimaOps in a browser · http://127.0.0.1:{port} · state {}",
            state.display()
        );
        std::io::stdout().flush()?;
        tokio::select! {
            res = axum::serve(listener, router(app)).into_future() => res?,
            _ = async {
                while !stop.load(Ordering::Acquire) {
                    tokio::time::sleep(Duration::from_millis(75)).await;
                }
            } => {}
        }
        Ok(())
    });
    dialogs.lock().unwrap().clear();
    client.close();
    rt.shutdown_timeout(Duration::from_secs(1));
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use tower::ServiceExt;
    async fn call(router: &Router, path: &str, q: Option<V>) -> Response {
        let req = Request::builder()
            .method(if q.is_some() { "POST" } else { "GET" })
            .uri(path)
            .header("host", "127.0.0.1:7471")
            .header("origin", "http://127.0.0.1:7471")
            .header("content-type", "application/json")
            .body(Body::from(q.map(|v| v.to_string()).unwrap_or_default()))
            .unwrap();
        router.clone().oneshot(req).await.unwrap()
    }
    async fn packet(r: &Router, q: V) {
        assert_eq!(call(r, "/packet", Some(q)).await.status(), 204)
    }
    async fn event(rx: &mut broadcast::Receiver<Arc<V>>, kind: &str) -> V {
        tokio::time::timeout(Duration::from_secs(12), async {
            loop {
                let v = rx.recv().await.unwrap();
                assert_ne!(v["type"], "error", "{v}");
                if v["type"] == kind {
                    return (*v).clone();
                }
            }
        })
        .await
        .unwrap()
    }
    #[test]
    fn origins() {
        let mut h = HeaderMap::new();
        h.insert("host", "localhost:7471".parse().unwrap());
        assert!(local(&h, 7471));
        h.insert("origin", "http://evil.example".parse().unwrap());
        assert!(!local(&h, 7471));
        h.remove("origin");
        h.insert("host", "evil.example:7471".parse().unwrap());
        assert!(!local(&h, 7471));
    }
    #[tokio::test]
    async fn browser_contract() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let state = dir.path().join("state");
        let app = setup(&state, &[], 7471, false, "")?;
        let mut rx = app.events.subscribe();
        let router = router(app.clone());
        let page = call(&router, "/", None).await;
        assert_eq!(page.status(), 200);
        let text = utf8(&to_bytes(page.into_body(), 10_000_000).await?);
        assert!(
            text.contains("data-mode=\"desktop\"")
                && text.contains("connect-src 'self'")
                && text.contains("new EventSource('/events')")
        );
        let sse = call(&router, "/events", None).await;
        assert_eq!(sse.headers()["content-type"], "text/event-stream");
        packet(
            &router,
            json!({"id":"research_desk","type":"create-project","name":"Demo","folder":dir.path()}),
        )
        .await;
        let member = event(&mut rx, "membership").await;
        let mut stream = sse.into_body().into_data_stream();
        for expected in ["opening", "opening", "membership"] {
            let frame = tokio::time::timeout(Duration::from_secs(3), stream.next())
                .await?
                .unwrap()?;
            let text = utf8(&frame);
            let message: V = serde_json::from_str(text.strip_prefix("data: ").unwrap().trim())?;
            assert_eq!(message["type"], expected);
            if expected == "membership" {
                assert_eq!(message, member);
            }
        }
        let k = &member["id"];
        packet(&router, json!({"id":k,"type":"focus"})).await;
        packet(&router, json!({"id":k,"type":"new-file","path":"a.txt"})).await;
        let ask = event(&mut rx, "host-dialog").await;
        let approval = json!({"id":ask["dialog"],"ok":true});
        assert_eq!(
            call(&router, "/dialog", Some(approval.clone()))
                .await
                .status(),
            204
        );
        assert_eq!(call(&router, "/dialog", Some(approval)).await.status(), 404);
        event(&mut rx, "created").await;
        assert!(dir.path().join("Demo/a.txt").is_file());
        packet(
            &router,
            json!({"id":k,"type":"patch","data":{"fields":{"report":"notes"}}}),
        )
        .await;
        assert_eq!(app.client.seed()?["notebooks"][s(k)]["report"], "notes");
        app.client.close();
        Ok(())
    }

    #[tokio::test]
    async fn page_cache_hits_and_invalidates() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let state = dir.path().join("state");
        let app = setup(&state, &[], 7471, false, "")?;
        let router = router(app.clone());
        let first = call(&router, "/", None).await;
        assert_eq!(first.status(), 200);
        assert!(app.page_cache.lock().unwrap().is_some());
        let second = call(&router, "/", None).await;
        assert_eq!(second.status(), 200);
        packet(
            &router,
            json!({"id":"research_desk","type":"patch","data":{"fields":{"report":"fresh"}}}),
        )
        .await;
        assert!(app.page_cache.lock().unwrap().is_none());
        let third = call(&router, "/", None).await;
        assert_eq!(third.status(), 200);
        let html = utf8(&to_bytes(third.into_body(), 10_000_000).await?);
        assert!(html.contains("fresh"));
        app.client.close();
        Ok(())
    }
    #[tokio::test]
    async fn a_task_page_opens_sandboxed_in_a_new_tab() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let state = dir.path().join("state");
        let app = setup(&state, &[], 7471, false, "")?;
        let mut rx = app.events.subscribe();
        let router = router(app.clone());
        let copy = state.join("work/run1/site");
        fs::create_dir_all(copy.join("styles"))?;
        fs::write(
            copy.join("index.html"),
            "<link rel=stylesheet href=styles/main.css>",
        )?;
        fs::write(copy.join("styles/main.css"), "body{color:red}")?;
        fs::write(copy.join(".env"), "TOKEN=1")?;
        packet(
            &router,
            json!({"id":"research_desk","type":"page-preview","run":"run1","file":"index.html"}),
        )
        .await;
        assert_eq!(
            event(&mut rx, "open").await["url"],
            "/preview/run1/index.html"
        );
        let page = call(&router, "/preview/run1/index.html", None).await;
        assert_eq!(page.status(), 200);
        let csp = page.headers()["content-security-policy"]
            .to_str()?
            .to_string();
        assert!(csp.starts_with("sandbox allow-scripts;") && !csp.contains("allow-same-origin"));
        let css = call(&router, "/preview/run1/styles/main.css", None).await;
        assert_eq!(css.headers()["content-type"], "text/css; charset=utf-8");
        assert_eq!(
            utf8(&to_bytes(css.into_body(), 1000).await?),
            "body{color:red}"
        );
        for bad in [
            "/preview/run1/.env",
            "/preview/run1/../../x",
            "/preview/run2/index.html",
        ] {
            assert_eq!(call(&router, bad, None).await.status(), 404, "{bad}");
        }
        app.client.close();
        Ok(())
    }
}
