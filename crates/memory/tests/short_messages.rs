//! What short messages bring along on their own (FR-mem-18): 「好的」 or "go on" nothing, 「王小明電話？」 its note.
//! Both sets were written by someone who had not seen the rule. The first led to one change of it (a word of the
//! title keeps its note); the second was looked at once, after that, and changed nothing: it is the fair measure.

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use anybot_embed::LocalEmbedder;
    use anybot_memory::context::{PER_MESSAGE, found_text};
    use anybot_memory::notes::{NoteWrite, save};
    use anybot_memory::search::{Ask, search};
    use anybot_memory::semantic::Semantic;
    use anybot_store::Db;
    use serde_json::Value;

    async fn notes(db: &Db, data: &Value) {
        for n in data["notes"].as_array().unwrap() {
            let s = |k: &str| n[k].as_str().map(str::to_owned);
            let note = NoteWrite {
                title: s("title"),
                kind: s("kind"),
                scope: Some("bot".into()),
                owner_bot: Some(1),
                body: s("body").unwrap(),
                made_by: "user".into(),
                author: "user".into(),
                ..NoteWrite::default()
            };
            save(db, note).await.unwrap();
        }
    }

    /// Titles brought with `text`: by the search alone (as before the rule), then with it.
    async fn brought(db: &Db, sem: &Semantic, text: &str) -> (Vec<String>, Vec<String>) {
        let now_ms = anybot_memory::now_ms();
        let ask = Ask {
            bot: Some(1),
            limit: PER_MESSAGE,
            now_ms,
        };
        let all = search(db, Some(sem), text, ask).await.unwrap();
        let told = found_text(db, Some(sem), 1, text, now_ms).await;
        (
            all.into_iter().map(|f| f.hit.title).collect(),
            told.items
                .iter()
                .map(|i| i["title"].as_str().unwrap().to_owned())
                .collect(),
        )
    }

    /// How often one set of messages goes wrong, by the search alone and with the rule.
    struct Wrong {
        /// Messages about nothing that brought a note.
        noise: [usize; 2],
        /// Messages about a note that did not bring it.
        missed: [usize; 2],
    }

    async fn wrong(name: &str, models: &Path, data: &str) -> Wrong {
        let data: Value = serde_json::from_str(data).unwrap();
        let db = Db::open(&anybot_store::scratch::path("memory-tests", name)).unwrap();
        notes(&db, &data).await;
        let sem = Semantic::new(db.clone(), Arc::new(LocalEmbedder::new(models)));
        sem.sync().await.unwrap();
        let (mut noise, mut missed) = ([0, 0], [0, 0]);
        let nothing = data["nothing"].as_array().unwrap();
        for q in nothing.iter().map(|q| q.as_str().unwrap()) {
            let (all, told) = brought(&db, &sem, q).await;
            noise[0] += usize::from(!all.is_empty());
            noise[1] += usize::from(!told.is_empty());
            if !told.is_empty() {
                eprintln!("{name}: brought for nothing: {q} -> {told:?}");
            }
        }
        let wanted = data["wanted"].as_array().unwrap();
        for w in wanted {
            let (q, title) = (w["q"].as_str().unwrap(), w["title"].as_str().unwrap());
            let (all, told) = brought(&db, &sem, q).await;
            let found = all.iter().any(|t| t == title);
            let kept = told.iter().any(|t| t == title);
            missed[0] += usize::from(!found);
            missed[1] += usize::from(!kept);
            if !kept {
                eprintln!("{name}: missed: {q} -> {title}, found by the search: {found}");
            }
        }
        eprintln!(
            "{name}: brought for nothing {noise:?} of {}, missed {missed:?} of {}",
            nothing.len(),
            wanted.len()
        );
        Wrong { noise, missed }
    }

    // FR-mem-18, INV-mem-9: the real built-in model (downloaded the first time)
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "downloads and runs the real model; make check-all runs it"]
    async fn real_short_messages_bring_a_note_only_when_they_are_about_one() {
        let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/embed-real");
        let one = include_str!("fixtures/short_messages.json");
        let two = include_str!("fixtures/short_messages_2.json");
        for (name, data) in [("short-1", one), ("short-2", two)] {
            let w = wrong(name, &models, data).await;
            assert!(w.noise[1] * 3 <= w.noise[0], "{name}: {:?}", w.noise);
            assert!(w.missed[1] <= w.missed[0] + 4, "{name}: {:?}", w.missed);
        }
    }
}
