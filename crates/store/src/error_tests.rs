//! Tests of how store errors read to a person and how the helpers build them.

use super::Error;

#[test]
fn messages_with_parameters_fill_them_in() {
    assert!(
        Error::BotNameTaken("小明".into())
            .to_string()
            .contains("小明")
    );
    assert!(Error::NoSuchProvider(42).to_string().contains("42"));
    assert!(Error::SecretUnreadable(9).to_string().contains('9'));
    assert!(Error::NoSuchChange(77).to_string().contains("77"));
    assert!(
        Error::BadTarget("bot 3".into())
            .to_string()
            .contains("bot 3")
    );
    let busy = Error::ProviderInUse(vec!["甲".into(), "乙".into()]).to_string();
    assert!(busy.contains("甲、乙"), "{busy}");
}

#[test]
fn every_translated_message_is_found_in_the_catalog() {
    let all = [
        Error::NoSuchBot(1),
        Error::NoSuchGroup(1),
        Error::NoSuchSecret(1),
        Error::TooManyModels,
        Error::BadTitle,
        Error::BadGroupName,
        Error::GroupNameTaken,
        Error::GroupTooSmall,
        Error::BadMembers,
        Error::BadBotText("desc_long"),
        Error::BadPack("pack_version"),
    ];
    for e in all {
        let text = e.to_string();
        assert!(!text.is_empty());
        assert!(
            !text.starts_with("err."),
            "no catalog entry for {e:?}: {text}"
        );
    }
}

#[test]
fn plain_messages_say_what_happened() {
    assert_eq!(Error::BadAttachment.to_string(), "bad attachment id");
    assert_eq!(
        Error::WriterGone.to_string(),
        "writer thread is not running"
    );
    let new = Error::TooNew { found: 9, known: 3 }.to_string();
    assert!(new.contains('9') && new.contains('3'), "{new}");
    let failed = Error::RestoreFailed {
        name: "0003_x",
        backup: "/b/a.db".into(),
        restore: "disk full".into(),
    }
    .to_string();
    assert!(
        failed.contains("0003_x") && failed.contains("/b/a.db") && failed.contains("disk full")
    );
}

#[test]
fn io_error_names_the_path_and_keeps_the_cause() {
    let e = Error::io("/nowhere/file", std::io::Error::other("boom"));
    let text = e.to_string();
    assert!(
        text.contains("/nowhere/file") && text.contains("boom"),
        "{text}"
    );
    assert!(matches!(e, Error::Io { .. }));
}

#[test]
fn refused_secret_carries_a_code_and_no_value() {
    let e = Error::bad_secret("secret_name_taken", &[("name", "k")]);
    let Error::BadSecret(coded) = &e else {
        panic!("wrong variant {e:?}");
    };
    let (code, params) = anybot_core::decode(coded).unwrap();
    assert_eq!(code, "secret_name_taken");
    assert_eq!(params, vec![("name".to_owned(), "k".to_owned())]);
    // shown flat, as a log line would
    assert_eq!(e.to_string(), "secret_name_taken(name=k)");
}

#[test]
fn master_key_problem_is_coded_too() {
    let e = Error::master_key("master_key_no_edit", &[]);
    assert!(matches!(&e, Error::MasterKey(c) if anybot_core::decode(c).is_some()));
    assert_eq!(e.to_string(), "master_key_no_edit");
}

#[test]
fn foreign_errors_convert_with_question_mark() {
    fn sql() -> super::Result<()> {
        rusqlite::Connection::open_in_memory()?.execute_batch("NOT SQL")?;
        Ok(())
    }
    fn json() -> super::Result<serde_json::Value> {
        Ok(serde_json::from_str("{")?)
    }
    assert!(matches!(sql(), Err(Error::Sqlite(_))));
    assert!(matches!(json(), Err(Error::Json(_))));
    assert!(json().unwrap_err().to_string().starts_with("json: "));
    assert!(sql().unwrap_err().to_string().starts_with("sqlite: "));
}
