// SPDX-License-Identifier: AGPL-3.0-or-later

//! REST and WebSocket hold the same rules: who may sign a gate, when a remote session needs its code, and that
//! rights in one project give none in another.

use std::net::SocketAddr;

use arima_auth::VaultKey;
use arima_db::Db;
use arima_server::{router_with_state, AppState, ServerConfig};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as WsMsg;

const REMOTE: &str = "https://hq.example";

struct Hq {
    addr: SocketAddr,
    state: AppState,
    local: String,
    owner: String,
    operator: String,
    operator_id: String,
    alpha: String,
    _dir: TempDir,
}

async fn post(addr: SocketAddr, method: &str, path: &str, origin: &str, cookie: Option<&str>, body: Value) -> (u16, Option<String>, Value) {
    let payload = body.to_string();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nOrigin: {origin}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", payload.len());
    if let Some(c) = cookie {
        req.push_str(&format!("Cookie: hq_sid={c}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(&payload);
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw).into_owned();
    let code = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let set = text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("set-cookie").then(|| v.trim().split(';').next()?.strip_prefix("hq_sid=").map(str::to_owned))?
    });
    let body = text.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or(Value::Null);
    (code, set, body)
}

async fn hq() -> Hq {
    let dir = TempDir::new().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let local = format!("http://127.0.0.1:{}", addr.port());
    let cfg = ServerConfig {
        port: addr.port(),
        preview_port: addr.port() + 1,
        bootstrap_token: "holes-boot-token".into(),
        local_origins: vec![local.clone()],
        allowed_origins: vec![REMOTE.into()],
        preview_origin: None,
        trust_proxy: false,
        same_origin: false,
        data_root: Some(dir.path().to_path_buf()),
        allow_private_connections: false,
    };
    let state = AppState::new(Db::open(&dir.path().join("arima.db")).unwrap(), VaultKey::from_bytes([5u8; 32]), cfg);
    state.ensure_default_project("Alpha", "alpha", "/tmp/alpha").unwrap();
    let app = router_with_state(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let boot = post(addr, "POST", "/api/login", &local, None, json!({ "token": "holes-boot-token" })).await.1.unwrap();
    assert_eq!(post(addr, "POST", "/api/projects", &local, Some(&boot), json!({ "name": "Beta", "slug": "beta" })).await.0, 200);
    let mut cookies = Vec::new();
    let mut operator_id = String::new();
    for (name, pw, role) in [("Boss", "owner-password-1234", "owner"), ("Op", "operator-password-12", "operator")] {
        let (code, _, made) = post(addr, "POST", "/api/users", &local, Some(&boot), json!({ "name": name, "password": pw, "role": role })).await;
        assert_eq!(code, 200);
        operator_id = made["user"]["id"].as_str().unwrap().to_owned();
        cookies.push(post(addr, "POST", "/api/auth/login", &local, None, json!({ "name": name, "password": pw })).await.1.unwrap());
    }
    let alpha = state.default_project().unwrap().0;
    Hq { addr, state, local, owner: cookies.remove(0), operator: cookies.remove(0), operator_id, alpha, _dir: dir }
}

async fn ws_ack(hq: &Hq, cookie: &str, query: &str, cmd: &str, args: Value) -> Value {
    let mut req = format!("ws://{}/ws{query}", hq.addr).into_client_request().unwrap();
    req.headers_mut().insert("Cookie", format!("hq_sid={cookie}").parse().unwrap());
    req.headers_mut().insert("Origin", hq.local.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    ws.send(WsMsg::Text(json!({ "id": "c1", "cmd": cmd, "args": args }).to_string().into())).await.unwrap();
    loop {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.expect("an ack").unwrap().unwrap();
        let v: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        if v["type"] == "command-ack" {
            return v;
        }
    }
}

#[tokio::test]
async fn rest_gates_are_signed_by_the_caller_owner_only_and_need_the_code_remotely() {
    let hq = hq().await;
    let path = format!("/api/projects/{}/gates", hq.alpha);
    let body = json!({ "taskId": "T1", "gateId": "reviewed", "state": "passed", "byId": "nyx" });

    assert_eq!(post(hq.addr, "POST", &path, &hq.local, Some(&hq.operator), body.clone()).await.0, 403, "an operator can't record a gate");
    assert_eq!(post(hq.addr, "POST", &path, REMOTE, Some(&hq.owner), body.clone()).await.0, 403, "remote without the code");
    assert!(hq.state.inner.gates.list_for_task(&hq.alpha, "T1").unwrap().is_empty());
    let (code, _, res) = post(hq.addr, "POST", &path, &hq.local, Some(&hq.owner), body).await;
    assert_eq!(code, 200, "{res}");
    assert_eq!(res["gateEvent"]["byId"], "Boss", "the body can't name the signer");
}

#[tokio::test]
async fn rest_owner_only_cards_need_the_code_remotely() {
    use arima_core::{DecisionPayload, DecisionStatus, VisualDecision};
    let hq = hq().await;
    let id = "dec-skill";
    hq.state
        .inner
        .decisions
        .upsert(&VisualDecision {
            id: id.into(),
            project_id: hq.alpha.clone(),
            from_id: "hq".into(),
            task_id: None,
            title: "Check the skill".into(),
            details: String::new(),
            waiting: false,
            owner_only: true,
            status: DecisionStatus::Open,
            payload: DecisionPayload::SkillScan { pack: "acme/x".into(), findings: Vec::new() },
            form: None,
            answer: None,
            note: None,
            created_at: "2026-12-03T00:00:00Z".into(),
            closed_at: None,
        })
        .unwrap();
    let path = format!("/api/projects/{}/decisions/{id}/resolve", hq.alpha);
    let (code, _, res) = post(hq.addr, "POST", &path, REMOTE, Some(&hq.owner), json!({ "chosenSide": "approve" })).await;
    assert_eq!(code, 403, "{res}");
    assert!(res.to_string().contains("step-up"), "{res}");
}

#[tokio::test]
async fn rights_in_one_project_give_none_over_another_projects_meeting() {
    let hq = hq().await;
    let role = format!("/api/projects/proj-beta/roles/{}", hq.operator_id);
    assert_eq!(post(hq.addr, "PUT", &role, &hq.local, Some(&hq.owner), json!({ "role": "viewer" })).await.0, 200);
    let (code, _, made) = post(hq.addr, "POST", "/api/projects/proj-beta/meetings", &hq.local, Some(&hq.owner), json!({ "title": "Beta only" })).await;
    assert_eq!(code, 200, "{made}");
    let id = made["meeting"]["id"].as_str().unwrap().to_owned();
    let before = hq.state.inner.meetings.get_session(&id).unwrap().unwrap().status;

    for (cmd, args) in [("joinMeeting", json!([id, "decline"])), ("addMeetingTurn", json!([id, "do this"])), ("commitMeetingMinutes", json!([id]))] {
        let ack = ws_ack(&hq, &hq.operator, &format!("?project={}", hq.alpha), cmd, args).await;
        assert_eq!(ack["ok"], false, "{cmd}: {ack}");
    }
    for (suffix, body) in [("join", json!({ "action": "decline" })), ("turns", json!({ "text": "do this" })), ("commit", json!({}))] {
        let path = format!("/api/projects/{}/meetings/{id}/{suffix}", hq.alpha);
        assert_eq!(post(hq.addr, "POST", &path, &hq.local, Some(&hq.operator), body).await.0, 404, "{suffix}");
    }
    assert_eq!(hq.state.inner.meetings.get_session(&id).unwrap().unwrap().status, before);
}

#[tokio::test]
async fn naming_a_project_by_slug_or_a_made_up_id_does_not_shed_a_viewer_role() {
    let hq = hq().await;
    let role = format!("/api/projects/{}/roles/{}", hq.alpha, hq.operator_id);
    assert_eq!(post(hq.addr, "PUT", &role, &hq.local, Some(&hq.owner), json!({ "role": "viewer" })).await.0, 200);
    for query in [format!("?project={}", hq.alpha), "?project=alpha".into(), "?project=nope".into()] {
        let ack = ws_ack(&hq, &hq.operator, &query, "createBoard", json!(["Sneaky"])).await;
        assert!(ack["error"].as_str().is_some_and(|e| e.contains("viewer")), "{query}: {ack}");
    }
}
