//! Tests of the CSV import of logins: column finding, skipped lines, the preview and what gets stored.

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use crate::test_support::Client;

fn table(text: &str) -> Vec<Vec<String>> {
    csv::parse(text)
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn import(c: &mut Client, csv: &str, commit: bool) -> crate::test_support::Reply {
    c.post("/api/secrets/import", json!({"csv": csv, "commit": commit}))
        .await
}

fn statuses(r: &Value) -> Vec<&str> {
    r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["status"].as_str().unwrap())
        .collect()
}

#[test]
fn the_host_is_what_stands_between_the_scheme_and_the_path() {
    assert_eq!(host_of("https://example.com/login?x=1"), "example.com");
    assert_eq!(host_of("http://host:8080#top"), "host:8080");
    assert_eq!(host_of("example.org/path"), "example.org");
    assert_eq!(host_of(""), "");
}

#[test]
fn a_column_is_found_by_any_of_its_names_ignoring_case_and_spaces() {
    let header: Vec<String> = [" Title ", "Login URI", "USERNAME"]
        .map(String::from)
        .to_vec();
    assert_eq!(column(&header, NAME), Some(0));
    assert_eq!(column(&header, URL), Some(1));
    assert_eq!(column(&header, USER), Some(2));
    assert_eq!(column(&header, PASS), None);
}

#[test]
fn a_login_without_a_title_is_named_after_its_site_then_its_user() {
    let rows = table(
        "name,url,username,password\n,https://a.com/x,me,p\n,,only-user,p\nTitled,https://b.com,u,p\n",
    );
    let names: Vec<String> = lines(&rows).into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["a.com", "only-user", "Titled"]);
}

#[test]
fn only_login_lines_are_taken_when_there_is_a_type_column() {
    let rows = table(
        "type,name,login_uri,login_username,login_password\nlogin,a,https://a.com,u,p\nNOTE,n,,,\ncard,c,,,\nLogin,b,https://b.com,u,p\n",
    );
    let names: Vec<String> = lines(&rows).into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn several_addresses_on_separate_lines_are_kept_in_order_and_blank_ones_dropped() {
    let rows = table(
        "name,login_uri,login_username,login_password\nx,\"https://a.com\n\nhttps://b.com\",u,p\n",
    );
    let l = &lines(&rows)[0];
    assert_eq!(l.fields["sites"], json!(["https://a.com", "https://b.com"]));
    assert_eq!(l.fields["password"], "p");
}

#[test]
fn a_file_with_only_a_header_or_nothing_has_no_lines() {
    assert!(lines(&table("")).is_empty());
    assert!(lines(&table("name,url\n")).is_empty());
}

#[test]
fn the_code_of_a_store_error_is_its_catalog_code_or_the_general_one() {
    let bad = anybot_store::Error::BadSecret(anybot_core::coded("secret_login_password", &[]));
    assert_eq!(code_of(&bad), "secret_login_password");
    assert_eq!(
        code_of(&anybot_store::Error::WriterGone),
        "secret_fields_bad"
    );
    assert_eq!(
        code_of(&anybot_store::Error::BadSecret("plain text".into())),
        ""
    );
}

#[tokio::test]
async fn the_preview_numbers_lines_from_the_first_data_row_and_stores_nothing() {
    let mut c = login("import-preview").await;
    let r = import(
        &mut c,
        "name,url,username,password\na,https://a.com,u,p\nb,https://b.com,u,\n",
        false,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(statuses(&r.json), ["ok", "error"]);
    assert_eq!(
        (
            r.json["rows"][0]["line"].as_i64(),
            r.json["rows"][1]["line"].as_i64()
        ),
        (Some(2), Some(3))
    );
    assert_eq!(r.json["rows"][0]["site"], "https://a.com");
    assert_eq!(r.json["imported"], 0);
    assert_eq!(c.get("/api/secrets").await.json["secrets"], json!([]));
}

// FR-sec-21
#[tokio::test]
async fn the_same_login_twice_in_one_file_is_added_once_and_the_second_is_marked_existing() {
    let mut c = login("import-twice").await;
    let csv = "name,url,username,password\na,https://a.com,u,p1\na,https://a.com,u,p2\na,https://a.com,other,p3\n";
    let preview = import(&mut c, csv, false).await;
    assert_eq!(statuses(&preview.json), ["ok", "exists", "ok"]);
    let done = import(&mut c, csv, true).await;
    assert_eq!(done.json["imported"], 2);
    assert_eq!(
        c.get("/api/secrets").await.json["secrets"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn names_that_are_too_long_or_hold_braces_are_errors_not_imports() {
    let mut c = login("import-names").await;
    let long = "字".repeat(41);
    let csv = format!(
        "name,url,username,password\n{long},https://a.com,u,p\n{{x}},https://b.com,u,p\n{},https://c.com,u,p\n",
        "字".repeat(40)
    );
    let r = import(&mut c, &csv, true).await;
    assert_eq!(statuses(&r.json), ["error", "error", "ok"]);
    assert_eq!(r.json["rows"][0]["code"], "secret_name_long");
    assert_eq!(r.json["rows"][1]["code"], "secret_name_long");
    assert_eq!(r.json["imported"], 1);
}

#[tokio::test]
async fn a_one_password_export_with_a_two_step_secret_is_imported_without_leaking_values() {
    let mut c = login("import-1password").await;
    let csv = "Title,Url,Username,Password,OTPAuth,Notes\nBank,https://bank.com,me,Sup3r-secret-pw,gezdgnbvgy3tqojq,hi\n";
    let r = import(&mut c, csv, true).await;
    assert_eq!(r.json["imported"], 1);
    assert!(!r.text.contains("Sup3r-secret-pw"));
    let list = c.get("/api/secrets").await;
    assert_eq!(list.json["secrets"][0]["name"], "Bank");
    assert_eq!(list.json["secrets"][0]["kind"], "login");
    assert!(!list.text.contains("Sup3r-secret-pw"));
}

#[tokio::test]
async fn a_file_without_logins_or_with_too_many_is_refused_with_its_code() {
    let mut c = login("import-limits").await;
    let r = import(&mut c, "type,name\nnote,x\n", false).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("secret_import_empty"))
    );
    let mut big = String::from("name,url,username,password\n");
    for i in 0..=MAX_ROWS {
        big.push_str(&format!("n{i},https://a.com,u{i},p\n"));
    }
    let r = import(&mut c, &big, true).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("secret_import_many"))
    );
    assert_eq!(c.get("/api/secrets").await.json["secrets"], json!([]));
}

#[tokio::test]
async fn importing_needs_a_login() {
    let mut c = Client::fresh("import-nologin");
    let r = import(&mut c, "name,url,username,password\na,b,c,d\n", true).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
