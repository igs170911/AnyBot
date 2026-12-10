//! Tests of the machine API: the pairing code and the hands' door.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

// FR-mach-4
#[tokio::test]
async fn a_pair_code_is_six_digits_with_the_command_and_a_new_one_replaces_it() {
    let mut c = login("machines_code").await;
    let host = [("host", "10.0.0.25:7700")];
    let r = c
        .send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &host,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let code = r.json["code"].as_str().unwrap().to_owned();
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|ch| ch.is_ascii_digit()));
    assert_eq!(
        r.json["command"],
        json!(format!("anybot join 10.0.0.25 {code}"))
    );
    let ten_minutes = anybot_store::PAIR_TTL_MS;
    let left = r.json["expires_ms"].as_i64().unwrap() - anybot_store_now();
    assert!(left > ten_minutes - 5_000 && left <= ten_minutes);
    // a port that is not the default stays in the command
    let r2 = c
        .send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &[("host", "nas.local:7801")],
        )
        .await;
    let code2 = r2.json["code"].as_str().unwrap();
    assert_eq!(
        r2.json["command"],
        json!(format!("anybot join nas.local:7801 {code2}"))
    );
    if code != code2 {
        let old =
            c.db.take_pair_code(&code, anybot_store_now())
                .await
                .unwrap();
        assert_eq!(old, Err(anybot_store::PairError::Wrong));
    }
    assert_eq!(
        c.db.take_pair_code(code2, anybot_store_now())
            .await
            .unwrap(),
        Ok(())
    );
}

fn anybot_store_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

#[tokio::test]
async fn pairing_needs_login_but_the_hands_door_does_not() {
    let mut c = Client::fresh("machines_auth");
    assert_eq!(
        c.send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &[]
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    // not a WebSocket request: the door answers itself, it does not ask for a login
    let r = c.get("/api/machine/ws").await;
    assert_ne!(r.status, StatusCode::UNAUTHORIZED);
}

async fn hand(c: &Client, name: &str) -> i64 {
    c.db.add_machine(
        name.into(),
        format!("hash-{name}"),
        String::new(),
        "{}".into(),
        "0.1.0".into(),
    )
    .await
    .unwrap()
}

async fn send(
    c: &mut Client,
    method: Method,
    path: &str,
    body: Option<serde_json::Value>,
) -> crate::test_support::Reply {
    c.send(method, path, body, &[]).await
}

// FR-mach-3, FR-mach-6, FR-mach-7
#[tokio::test]
async fn the_list_has_the_host_first_online_and_the_hands_offline_until_they_connect() {
    let mut c = login("machines_list").await;
    let nas = hand(&c, "nas").await;
    let r = c.get("/api/machines").await;
    assert_eq!(r.status, StatusCode::OK);
    let list = r.json["machines"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["ref"], "host");
    assert_eq!(list[0]["online"], true);
    assert!(list[0]["caps"]["os"].is_string());
    assert_eq!(list[1]["id"], nas);
    assert_eq!(list[1]["online"], false);
    assert_eq!(r.json["host_version"], env!("CARGO_PKG_VERSION"));
}

// FR-mach-3, FR-mach-12
#[tokio::test]
async fn a_machine_is_renamed_and_given_an_alias_but_two_cannot_share_one() {
    let mut c = login("machines_edit").await;
    let nas = hand(&c, "nas").await;
    let other = hand(&c, "build").await;
    let r = send(
        &mut c,
        Method::PATCH,
        &format!("/api/machines/{nas}"),
        Some(json!({"name": "box", "alias": "家裡那台"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["name"], "box");
    assert_eq!(r.json["alias"], "家裡那台");
    // the same word, in another case, is taken by the first
    let clash = send(
        &mut c,
        Method::PATCH,
        &format!("/api/machines/{other}"),
        Some(json!({"alias": "BOX"})),
    )
    .await;
    assert_eq!(clash.status, StatusCode::CONFLICT);
    assert_eq!(clash.json["code"], "machine_name_taken");
    let empty = send(
        &mut c,
        Method::PATCH,
        &format!("/api/machines/{other}"),
        Some(json!({"name": "  "})),
    )
    .await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    let none = send(
        &mut c,
        Method::PATCH,
        "/api/machines/99",
        Some(json!({"name": "x"})),
    )
    .await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    // the host is renamed too
    let host = send(
        &mut c,
        Method::PATCH,
        "/api/machines/1",
        Some(json!({"name": "studio"})),
    )
    .await;
    assert_eq!(host.json["name"], "studio");
}

// FR-mach-9
#[tokio::test]
async fn removing_a_hand_kills_its_key_and_the_host_cannot_be_removed() {
    let mut c = login("machines_remove").await;
    let nas = hand(&c, "nas").await;
    let r = send(
        &mut c,
        Method::DELETE,
        &format!("/api/machines/{nas}"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(c.db.machine_by_key("hash-nas").await.unwrap().is_none());
    assert_eq!(
        send(
            &mut c,
            Method::DELETE,
            &format!("/api/machines/{nas}"),
            None
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let host = send(&mut c, Method::DELETE, "/api/machines/1", None).await;
    assert_eq!(host.status, StatusCode::BAD_REQUEST);
    assert_eq!(host.json["code"], "machine_host_fixed");
}

// FR-mach-11, FR-mach-12
#[tokio::test]
async fn a_person_switches_the_machine_of_a_conversation_and_the_chat_says_so() {
    let mut c = login("machines_thread").await;
    let nas = hand(&c, "nas").await;
    let bot =
        c.db.create_bot(anybot_store::NewBot {
            name: "b".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("b"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    let thread = c.db.thread_for_bot(bot).await.unwrap().unwrap().id;
    let path = format!("/api/threads/{thread}/machine");
    let r = c.get(&path).await;
    assert_eq!(r.json["current"], 1);
    assert_eq!(r.json["machines"].as_array().unwrap().len(), 2);
    // an offline hand cannot be picked
    let off = send(&mut c, Method::PUT, &path, Some(json!({"machine": nas}))).await;
    assert_eq!(off.status, StatusCode::CONFLICT);
    assert_eq!(off.json["code"], "machine_offline");
    // the host again: nothing changes, no line in the chat
    let same = send(&mut c, Method::PUT, &path, Some(json!({"machine": 1}))).await;
    assert_eq!(same.json["current"], 1);
    assert!(
        c.db.thread_events_of_kind(thread, "chat.notice", 0, u64::MAX)
            .await
            .unwrap()
            .is_empty()
    );
    let gone = send(&mut c, Method::PUT, &path, Some(json!({"machine": 99}))).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let none = c.get("/api/threads/999/machine").await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}

// FR-mach-17
#[tokio::test]
async fn devices_show_where_they_signed_in_from_and_all_can_be_signed_out() {
    let mut c = login("machines_devices").await;
    let r = c.get("/api/devices").await;
    let devices = r.json["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0]["ip"], "192.168.1.10");
    assert_eq!(devices[0]["current"], true);
    let out = send(
        &mut c,
        Method::POST,
        "/api/devices/revoke-all",
        Some(json!({})),
    )
    .await;
    assert_eq!(out.status, StatusCode::OK);
    assert_eq!(c.get("/api/devices").await.status, StatusCode::UNAUTHORIZED);
    assert!(c.db.list_devices().await.unwrap().is_empty());
}

// FR-scr-24
#[tokio::test]
async fn the_host_says_how_its_screen_tool_stands_and_retry_tries_again() {
    let mut c = login("machines_screen").await;
    let r = c.get("/api/machines").await;
    let host = &r.json["machines"][0];
    let desktop = host["caps"]["screen"].as_bool().unwrap();
    let code = host["caps"]["screen_state"]["code"].as_str();
    // nothing was downloaded to find out: a computer with a desktop has not been checked yet
    assert_eq!(code, if desktop { Some("not_checked") } else { None });
    let id = host["id"].as_i64().unwrap();
    let r = c
        .send(
            Method::POST,
            &format!("/api/machines/{id}/screen/retry"),
            Some(json!({})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let state = &r.json["caps"]["screen_state"];
    // the tests pin no driver (nothing is downloaded), so the honest answer is that there is none
    assert!(state["ready"].is_null() || state["ready"] == false);
    assert_eq!(
        state["code"].as_str(),
        if desktop { Some("no_driver") } else { None }
    );
    let missing = c
        .send(
            Method::POST,
            "/api/machines/9999/screen/retry",
            Some(json!({})),
            &[],
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

// FR-mach-12
#[tokio::test]
async fn the_person_moves_a_conversation_to_a_machine_that_is_on_and_the_chat_says_so() {
    let mut c = login("machines_switch").await;
    let nas = hand(&c, "nas").await;
    let bot = c.post("/api/bots", json!({"name": "Mover"})).await.json["id"]
        .as_i64()
        .unwrap();
    let thread = c.get(&format!("/api/bots/{bot}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let path = format!("/api/threads/{thread}/machine");
    let now = c.get(&path).await;
    assert_eq!(now.status, StatusCode::OK, "{}", now.text);
    let host = now.json["current"].as_i64().unwrap();
    assert_eq!(now.json["machines"].as_array().unwrap().len(), 2);
    // a hand that is not connected cannot be picked, nor one that does not exist
    let off = send(&mut c, Method::PUT, &path, Some(json!({"machine": nas}))).await;
    assert_eq!(off.status, StatusCode::CONFLICT);
    assert_eq!(off.json["code"], "machine_offline");
    let none = send(&mut c, Method::PUT, &path, Some(json!({"machine": 999}))).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let lost = send(
        &mut c,
        Method::PUT,
        "/api/threads/999/machine",
        Some(json!({"machine": host})),
    )
    .await;
    assert_eq!(lost.status, StatusCode::NOT_FOUND);
    // back from the hand to this computer: one line in the chat
    c.db.set_thread_machine(thread, Some(nas)).await.unwrap();
    let back = send(&mut c, Method::PUT, &path, Some(json!({"machine": host}))).await;
    assert_eq!(back.status, StatusCode::OK, "{}", back.text);
    assert_eq!(back.json["current"], host);
    let notices = |c: &Client| {
        let db = c.db.clone();
        async move {
            db.thread_events_of_kind(thread, "chat.notice", 0, u64::MAX)
                .await
                .unwrap()
        }
    };
    let said = notices(&c).await;
    assert_eq!(said.len(), 1);
    assert!(said[0].data.body.contains("machine_switched"));
    // picking the one it is already on says nothing more
    send(&mut c, Method::PUT, &path, Some(json!({"machine": host}))).await;
    assert_eq!(notices(&c).await.len(), 1);
}
