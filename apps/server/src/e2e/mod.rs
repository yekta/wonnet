//! The server's real router on a fresh database per test. Google and Microsoft are played by a
//! small server that answers their token endpoints, enough of Gmail's API and Graph's `/me`;
//! Stalwart, when STALWART_URL is set, is real.

mod attachments;
mod avatars;
mod changes;
mod dates;
mod first_sync;
mod history;
mod imap;
mod mcp;
mod push;
mod rules;
mod search;
mod sign_in;
mod stalwart;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Form, Path, Query};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mail_protocol::Provider;
use reqwest::Url;
use reqwest::header::LOCATION;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::config::Config;
use crate::db::{self, AccountRow, NewAccount};
use crate::providers::{Connection, Synced};
use crate::{AppState, Inner, google, microsoft, router, seal};

const GOOGLE_CLIENT_ID: &str = "google-client";

pub struct Server {
    pub base: String,
    pub state: AppState,
    /// Follows no redirects, to look at where the browser would be sent.
    http: reqwest::Client,
    google: Arc<Mutex<FakeGoogle>>,
}

#[derive(Default)]
struct FakeGoogle {
    email: String,
    nonce: String,
    /// The raw messages Gmail was asked to send.
    sent: Vec<String>,
    /// The bodies of batchModify, as Gmail was asked to change labels.
    modified: Vec<Value>,
    /// How many sends Gmail refuses next, saying the user's quota is spent.
    refused_sends: usize,
    /// The messages at Gmail, newest first, each with its label ids.
    mailbox: Vec<(String, Vec<String>)>,
    /// The dates of messages that don't follow the mailbox's order, by id.
    dates: HashMap<String, i64>,
    /// The listings asked for: each query and its page token.
    listed: Vec<(String, Option<String>)>,
    /// How many message fetches Gmail refuses next.
    refused_fetches: usize,
    /// The messages whose metadata was fetched.
    fetched: Vec<String>,
    /// What the next history.list answers, once.
    history: Vec<Value>,
    /// Gmail's IMAP turns every sign-in down.
    imap_refused: bool,
    /// Gmail's IMAP never answers a fetch of a whole message, and counts those asked for.
    imap_stalls: bool,
    imap_stalled: usize,
    /// The scopes Microsoft says it granted.
    microsoft_scope: String,
}

/// What every message at the fake Gmail is: a note with a PDF attached.
pub const RAW_MESSAGE: &str = "Received: by 10.0.0.1 with SMTP id x; Tue, 14 Nov 2023 22:00:00 +0000\r\n\
    From: Cy <cy@example.com>\r\nTo: ann@gmail.com\r\nSubject: Plan\r\n\
    Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
    --b\r\nContent-Type: text/plain\r\n\r\nHere it is.\r\n\
    --b\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"plan.pdf\"\r\n\r\n%PDF-1.4\r\n\
    --b--\r\n";

pub fn config(base: &str) -> Config {
    Config {
        public_url: base.to_string(),
        database_url: String::new(),
        port: 0,
        google_client_id: GOOGLE_CLIENT_ID.into(),
        google_client_secret: "google-secret".into(),
        google_authorize_url: google::AUTHORIZE_URL.into(),
        google_token_url: String::new(),
        gmail_api_url: String::new(),
        gmail_imap_url: None,
        microsoft_client_id: "microsoft-client".into(),
        microsoft_client_secret: "microsoft-secret".into(),
        microsoft_authorize_url: microsoft::AUTHORIZE_URL.into(),
        microsoft_token_url: String::new(),
        graph_api_url: String::new(),
        secret_key: "test-secret".into(),
        dev_login: true,
        initial_sync_limit: 200,
        gmail_pubsub_topic: None,
        gmail_hook_token: Some("hook-token".into()),
        poll_interval: std::time::Duration::from_millis(300),
        workers: false,
        apns: None,
        fcm: None,
        gravatar_url: String::new(),
        site_url: String::new(),
    }
}

impl Server {
    pub async fn start(db: PgPool) -> Self {
        Self::start_with(db, |_| {}).await
    }

    /// With Gmail's IMAP played too, over the same mailbox.
    pub async fn start_with_imap(db: PgPool) -> Self {
        Self::start_with(db, |config| config.gmail_imap_url = Some(imap::FAKE.into())).await
    }

    pub async fn start_with(db: PgPool, configure: impl FnOnce(&mut Config)) -> Self {
        mail_protocol::tls::install();
        let google = Arc::new(Mutex::new(FakeGoogle::default()));
        let google_base = fake_google(google.clone()).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let mut config = config(&base);
        config.google_token_url = format!("{google_base}/token");
        config.gmail_api_url = format!("{google_base}/gmail/v1/users/me");
        config.microsoft_token_url = format!("{google_base}/microsoft/token");
        config.graph_api_url = format!("{google_base}/graph");
        configure(&mut config);
        if config.gmail_imap_url.as_deref() == Some(imap::FAKE) {
            config.gmail_imap_url = Some(imap::fake_imap(google.clone()).await);
        }
        // A pool of the server's own: a test's pool keeps the connections it opened counted against
        // one limit shared by every test, and tests starting together would wait on each other.
        let server_db = PgPoolOptions::new().max_connections(5).connect_lazy_with((*db.connect_options()).clone());
        let state = Arc::new(Inner {
            sealer: seal::Sealer::new(&config.secret_key),
            pusher: crate::push::Pusher::new(&config),
            config,
            background: crate::background_pool(&db),
            db: server_db,
            http: reqwest::Client::new(),
            avatars: crate::avatars::Avatars::new(reqwest::Client::new(), false),
            hub: Default::default(),
            workers: Default::default(),
            stopping: tokio::sync::watch::channel(false).0,
        });
        crate::start_background(&state).await;
        let app = router(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        Self { base, state, http, google }
    }

    /// Goes through Google as `email` and returns the `wonnet://auth` URL the app is sent to.
    pub async fn google_sign_in(&self, verifier: &str, ticket: Option<&str>, email: &str) -> Url {
        let response = self.google_answer(verifier, ticket, email).await;
        assert!(response.status().is_redirection(), "{}", response.text().await.unwrap());
        Url::parse(response.headers()[LOCATION].to_str().unwrap()).unwrap()
    }

    /// Goes through Google as `email` and answers where the browser is sent.
    pub async fn google_answer(&self, verifier: &str, ticket: Option<&str>, email: &str) -> reqwest::Response {
        let challenge = crate::sha256_hex(verifier.as_bytes());
        let mut start = format!("{}/auth/google/start?challenge={challenge}&state=app-state", self.base);
        if let Some(ticket) = ticket {
            start.push_str(&format!("&ticket={ticket}"));
        }
        let response = self.http.get(&start).send().await.unwrap();
        assert!(response.status().is_redirection(), "{}", response.text().await.unwrap());
        let google = Url::parse(response.headers()[LOCATION].to_str().unwrap()).unwrap();
        let query: HashMap<String, String> = google.query_pairs().into_owned().collect();
        assert_eq!(query["scope"], google::SCOPES);
        assert_eq!(query["access_type"], "offline");
        {
            let mut google = self.google.lock().unwrap();
            (google.email, google.nonce) = (email.into(), query["nonce"].clone());
        }
        let callback = format!("{}/auth/google/callback?code=google-code&state={}", self.base, query["state"]);
        self.http.get(callback).send().await.unwrap()
    }

    /// Goes through Microsoft as `email`, granting `scope`, and answers where the browser is sent.
    pub async fn microsoft_sign_in(&self, verifier: &str, email: &str, scope: &str) -> reqwest::Response {
        let challenge = crate::sha256_hex(verifier.as_bytes());
        let start = format!("{}/auth/microsoft/start?challenge={challenge}&state=app-state", self.base);
        let response = self.http.get(&start).send().await.unwrap();
        assert!(response.status().is_redirection(), "{}", response.text().await.unwrap());
        let microsoft = Url::parse(response.headers()[LOCATION].to_str().unwrap()).unwrap();
        let query: HashMap<String, String> = microsoft.query_pairs().into_owned().collect();
        assert_eq!(query["scope"], microsoft::SCOPES);
        assert_eq!(query["redirect_uri"], format!("{}/auth/microsoft/callback", self.base));
        {
            let mut fake = self.google.lock().unwrap();
            (fake.email, fake.microsoft_scope) = (email.into(), scope.into());
        }
        let callback = format!("{}/auth/microsoft/callback?code=microsoft-code&state={}", self.base, query["state"]);
        self.http.get(callback).send().await.unwrap()
    }

    pub async fn post(&self, path: &str, token: Option<&str>, body: Value) -> reqwest::Response {
        let mut request = self.http.post(format!("{}{path}", self.base)).json(&body);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        request.send().await.unwrap()
    }

    pub async fn get(&self, path: &str, token: Option<&str>) -> reqwest::Response {
        let mut request = self.http.get(format!("{}{path}", self.base));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        request.send().await.unwrap()
    }

    pub async fn delete(&self, path: &str, token: Option<&str>) -> reqwest::Response {
        let mut request = self.http.delete(format!("{}{path}", self.base));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        request.send().await.unwrap()
    }

    pub async fn user_of(&self, token: &str) -> Option<uuid::Uuid> {
        crate::api::user_of_token(&self.state, token).await.unwrap()
    }

    /// A user signed in with the dev login, with a Gmail account the fake Google plays.
    pub async fn gmail_user(&self, email: &str) -> (String, Uuid, AccountRow) {
        let response = self.post("/api/dev/login", None, json!({ "email": email })).await;
        let token = response.json::<Value>().await.unwrap()["token"].as_str().unwrap().to_string();
        let user_id = self.user_of(&token).await.unwrap();
        let credentials = self.state.sealer.seal(json!({ "refresh_token": "refresh" }).to_string().as_bytes());
        let account = NewAccount { user_id, provider: Provider::Gmail, address: email, login: "", credentials };
        let account_id = db::upsert_account(&self.state.db, account).await.unwrap();
        (token, user_id, db::account(&self.state.db, account_id).await.unwrap().unwrap())
    }

    pub fn sent(&self) -> Vec<String> {
        self.google.lock().unwrap().sent.clone()
    }

    pub fn refuse_sends(&self, count: usize) {
        self.google.lock().unwrap().refused_sends = count;
    }

    /// What the fake Gmail holds, newest first.
    pub fn fill(&self, mailbox: Vec<(String, Vec<String>)>) {
        self.google.lock().unwrap().mailbox = mailbox;
    }

    /// Gmail gives the message this date rather than one that follows its place.
    pub fn date(&self, id: &str, date: i64) {
        self.google.lock().unwrap().dates.insert(id.into(), date);
    }

    pub fn listed(&self) -> Vec<(String, Option<String>)> {
        self.google.lock().unwrap().listed.clone()
    }

    pub fn refuse_fetches(&self, count: usize) {
        self.google.lock().unwrap().refused_fetches = count;
    }

    pub fn fetched(&self) -> Vec<String> {
        std::mem::take(&mut self.google.lock().unwrap().fetched)
    }

    pub fn stall_imap(&self) {
        self.google.lock().unwrap().imap_stalls = true;
    }

    pub fn imap_stalled(&self) -> usize {
        self.google.lock().unwrap().imap_stalled
    }

    pub fn refuse_imap(&self) {
        self.google.lock().unwrap().imap_refused = true;
    }

    pub fn history(&self, history: Vec<Value>) {
        self.google.lock().unwrap().history = history;
    }

    pub fn modified(&self) -> Vec<Value> {
        self.google.lock().unwrap().modified.clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.state.stopping.send_replace(true);
        self.state.workers.stop_all();
        let db = self.state.db.clone();
        tokio::spawn(async move { db.close().await });
    }
}

async fn fake_google(google: Arc<Mutex<FakeGoogle>>) -> String {
    let changes = google.clone();
    let modify = move |Json(body): Json<Value>| {
        changes.lock().unwrap().modified.push(body);
        async { Json(json!({})) }
    };
    // A label named "Taken" exists already; "Busy" finds Gmail unavailable.
    let create_label = |Json(body): Json<Value>| async move {
        match body["name"].as_str().unwrap_or_default() {
            "Taken" => (axum::http::StatusCode::CONFLICT, Json(json!({}))),
            "Busy" => (axum::http::StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))),
            name => (axum::http::StatusCode::OK, Json(json!({ "id": format!("Label_{name}") }))),
        }
    };
    let outbox = google.clone();
    // The multipart upload: the metadata, then the message.
    let send = move |body: String| {
        let message = body.split_once("Content-Type: message/rfc822\r\n\r\n").unwrap_or_default().1;
        let message = message.rsplit_once("\r\n--").unwrap_or_default().0;
        let mut google = outbox.lock().unwrap();
        let answer = if google.refused_sends > 0 {
            google.refused_sends -= 1;
            let reason =
                json!({ "error": { "status": "PERMISSION_DENIED", "errors": [{ "reason": "rateLimitExceeded" }] } });
            (axum::http::StatusCode::FORBIDDEN, Json(reason))
        } else {
            google.sent.push(message.to_string());
            let id = format!("sent-{}", google.sent.len());
            (axum::http::StatusCode::OK, Json(json!({ "id": id, "threadId": "sent-thread" })))
        };
        async move { answer }
    };
    // A message's raw MIME, or its metadata with the labels the mailbox gives it.
    let fetched = google.clone();
    let message = move |Path(id): Path<String>, Query(query): Query<HashMap<String, String>>| {
        let mut google = fetched.lock().unwrap();
        let answer = if google.refused_fetches > 0 {
            google.refused_fetches -= 1;
            (axum::http::StatusCode::BAD_REQUEST, Json(json!({})))
        } else if query.get("format").map(String::as_str) == Some("raw") {
            google.fetched.push(format!("raw:{id}"));
            (axum::http::StatusCode::OK, Json(json!({ "id": id, "raw": URL_SAFE_NO_PAD.encode(RAW_MESSAGE) })))
        } else {
            google.fetched.push(id.clone());
            let index = google.mailbox.iter().position(|(other, _)| *other == id).unwrap_or_default();
            let labels = google.mailbox.get(index).map(|(_, labels)| labels.clone()).unwrap_or_default();
            let date = google.dates.get(&id).copied().unwrap_or(1_700_000_000_000 - index as i64 * 1000);
            let payload = json!({ "headers": [{ "name": "From", "value": "Cy <cy@example.com>" }] });
            let metadata = json!({ "id": id, "threadId": id, "labelIds": labels, "internalDate": date.to_string(), "payload": payload });
            (axum::http::StatusCode::OK, Json(metadata))
        };
        async move { answer }
    };
    // The mailbox by query (`in:inbox`, `-in:inbox`, nothing older than 90 days), paged by offset.
    let listing = google.clone();
    let list = move |Query(query): Query<HashMap<String, String>>| {
        let mut google = listing.lock().unwrap();
        let q = query.get("q").cloned().unwrap_or_default();
        let token = query.get("pageToken").cloned();
        google.listed.push((q.clone(), token.clone()));
        let wanted: Vec<&String> =
            google.mailbox.iter().filter(|(_, labels)| matches(&q, labels)).map(|(id, _)| id).collect();
        let offset: usize = token.and_then(|token| token.parse().ok()).unwrap_or(0);
        let size: usize = query.get("maxResults").and_then(|size| size.parse().ok()).unwrap_or(100);
        let page: Vec<Value> = wanted.iter().skip(offset).take(size).map(|id| json!({ "id": id })).collect();
        let mut answer = json!({ "messages": page });
        if offset + size < wanted.len() {
            answer["nextPageToken"] = json!((offset + size).to_string());
        }
        async move { Json(answer) }
    };
    let changes = google.clone();
    let history = move || {
        let history = std::mem::take(&mut changes.lock().unwrap().history);
        async move { Json(json!({ "history": history, "historyId": "2" })) }
    };
    let send_as = || async {
        Json(json!({ "sendAs": [
            { "sendAsEmail": "ann@gmail.com", "displayName": "Ann Lee", "isPrimary": true, "isDefault": true },
            { "sendAsEmail": "ann@work.com", "displayName": "Ann at work", "verificationStatus": "accepted" },
            { "sendAsEmail": "ann@unverified.com", "verificationStatus": "pending" },
        ]}))
    };
    let microsoft = google.clone();
    let microsoft_token = move |Form(form): Form<HashMap<String, String>>| {
        let fake = microsoft.lock().unwrap();
        let answer = match form.get("grant_type").map(String::as_str) {
            Some("refresh_token") => {
                json!({ "access_token": "access", "expires_in": 3600, "refresh_token": "microsoft-renewed" })
            }
            _ => json!({
                "access_token": "access",
                "refresh_token": format!("microsoft-{}", fake.email),
                "scope": fake.microsoft_scope,
            }),
        };
        async move { Json(answer) }
    };
    let graph_user = google.clone();
    let me = move || {
        let email = graph_user.lock().unwrap().email.clone();
        async move { Json(json!({ "mail": null, "userPrincipalName": email })) }
    };
    let token = move |Form(form): Form<HashMap<String, String>>| {
        let google = google.lock().unwrap();
        let answer = match form.get("grant_type").map(String::as_str) {
            Some("refresh_token") => json!({ "access_token": "access", "expires_in": 3600 }),
            _ => {
                let claims = json!({
                    "iss": "https://accounts.google.com",
                    "aud": GOOGLE_CLIENT_ID,
                    "exp": chrono::Utc::now().timestamp() + 60,
                    "nonce": google.nonce,
                    "email": google.email,
                    "email_verified": true,
                });
                json!({
                    "id_token": google::id_token(&claims),
                    "access_token": "access",
                    "refresh_token": format!("refresh-{}", google.email),
                    "scope": google::SCOPES,
                })
            }
        };
        async move { Json(answer) }
    };
    let gmail = Router::new()
        .route("/profile", get(|| async { Json(json!({ "historyId": "1" })) }))
        .route("/labels", get(|| async { Json(json!({ "labels": [] })) }).post(create_label))
        .route("/messages/batchModify", post(modify))
        .route("/messages", get(list))
        .route("/history", get(history))
        .route("/messages/{id}", get(message))
        .route("/settings/sendAs", get(send_as));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .nest("/gmail/v1/users/me", gmail)
        .route("/upload/gmail/v1/users/me/messages/send", post(send))
        .route("/token", post(token))
        .route("/microsoft/token", post(microsoft_token))
        .route("/graph/me", get(me));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}

/// Whether a message with Gmail's `labels` is found by a search, as far as the tests search.
fn matches(query: &str, labels: &[String]) -> bool {
    let inbox = labels.iter().any(|label| label == "INBOX");
    if query.contains("category:") {
        return labels.iter().any(|label| label.starts_with("CATEGORY_") && label != "CATEGORY_PERSONAL");
    }
    if query.contains("older_than") {
        return false;
    }
    if query.contains("-in:inbox") {
        return !inbox;
    }
    !query.contains("in:inbox") || inbox
}

/// The code and state in the URL the app is sent back to.
/// A worker's pass, without the bodies it fetches ahead: it catches up, then lists a page more.
pub async fn pass(state: &AppState, connection: &Connection, account_id: Uuid) -> anyhow::Result<Synced> {
    let account = db::account(&state.db, account_id).await?.expect("the account");
    let synced = connection.background().sync(state, &account).await?;
    let account = db::account(&state.db, account_id).await?.expect("the account");
    Ok(connection.background().fill(state, &account).await?.unwrap_or(synced))
}

pub fn code_of(url: &Url) -> String {
    assert_eq!((url.scheme(), url.host_str()), ("wonnet", Some("auth")));
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(query["state"], "app-state");
    query["code"].clone()
}
