use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;

use super::{Server, pass};
use crate::providers::Connection;
use crate::workers;

#[sqlx::test]
async fn mail_dated_in_the_future_is_dated_by_when_it_arrived(db: PgPool) {
    let server = Server::start(db.clone()).await;
    let inbox = |id: &str| (id.to_string(), vec!["INBOX".to_string()]);
    server.fill(vec![inbox("future"), inbox("plain")]);
    server.date("future", (Utc::now() + Duration::days(4)).timestamp_millis());
    let (_, _, account) = server.gmail_user("ann@gmail.com").await;
    let connection = Connection::open(&server.state, &account).await.unwrap();
    while pass(&server.state, &connection, account.id).await.unwrap().syncing {}
    let state = async |id: &str| -> (DateTime<Utc>, bool, i64) {
        sqlx::query_as("SELECT date, bulk, rev FROM messages WHERE provider_id = $1")
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let (claimed, _, rev) = state("future").await;
    let plain = state("plain").await;
    assert!(claimed > Utc::now());

    workers::correct_dates(&server.state, &account, &connection).await.unwrap();
    let corrected = state("future").await;
    assert_eq!(corrected.0.to_rfc3339(), "2023-11-14T22:00:00+00:00");
    assert!(corrected.2 > rev, "the apps hear of it");
    assert_eq!(state("plain").await, plain);

    // Gmail's date comes again with a change to the message, and the corrected one stays.
    let labels = vec!["INBOX".to_string(), "CATEGORY_PROMOTIONS".to_string()];
    server.fill(vec![("future".into(), labels), inbox("plain")]);
    let added = json!([{ "message": { "id": "future", "threadId": "future" }, "labelIds": ["CATEGORY_PROMOTIONS"] }]);
    server.history(vec![json!({ "labelsAdded": added })]);
    pass(&server.state, &connection, account.id).await.unwrap();
    let (date, bulk, _) = state("future").await;
    assert!(bulk, "the message was fetched again");
    assert_eq!(date, corrected.0);
}
