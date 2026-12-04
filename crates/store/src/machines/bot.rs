//! Which machines a Bot may use and where a conversation works now (FR-mach-11).

use serde_json::Value;

use super::{HOST_ID, machine_ref, parse_machine_ref};
use crate::error::Result;
use crate::{Db, Target, ViewCtx};

fn view(bot: i64) -> ViewCtx {
    ViewCtx {
        bot: Some(bot),
        device: None,
    }
}

impl Db {
    /// The machines `bot` may use besides the host (setting `bot.machines`, a JSON list of machine refs).
    pub async fn bot_machines(&self, bot: i64) -> Result<Vec<i64>> {
        let (v, _) = self.get_setting("bot.machines", view(bot)).await?;
        let list: Vec<String> = v
            .as_str()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        Ok(list.iter().filter_map(|r| parse_machine_ref(r)).collect())
    }

    /// Put `machine` on the list of `bot`.
    pub async fn allow_machine(&self, bot: i64, machine: i64) -> Result<()> {
        let mut now = self.bot_machines(bot).await?;
        if machine != HOST_ID && !now.contains(&machine) {
            now.push(machine);
        }
        let refs: Vec<String> = now.into_iter().map(machine_ref).collect();
        let text = serde_json::to_string(&refs).unwrap_or_else(|_| "[]".to_owned());
        self.set_setting(
            "bot.machines",
            Target::Bot(bot),
            Value::String(text),
            "machine",
        )
        .await?;
        Ok(())
    }

    /// Where the Bot starts a conversation (setting `bot.machine_default`; the host when it names none that exists).
    pub async fn bot_default_machine(&self, bot: i64) -> Result<i64> {
        let (v, _) = self.get_setting("bot.machine_default", view(bot)).await?;
        let want = v.as_str().and_then(parse_machine_ref).unwrap_or(HOST_ID);
        let exists = self.get_machine(want).await?.is_some();
        Ok(if exists { want } else { HOST_ID })
    }

    /// The machine a conversation works on now: the one it was switched to, else the Bot's default.
    pub async fn machine_of_thread(&self, thread: i64, bot: i64) -> Result<i64> {
        match self.thread_machine(thread).await? {
            Some(id) => Ok(id),
            None => self.bot_default_machine(bot).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, HOST_ID, NewBot};

    async fn bot(db: &Db) -> i64 {
        db.create_bot(NewBot {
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
        .id
    }

    // FR-mach-11
    #[tokio::test]
    async fn a_conversation_starts_on_the_bots_default_and_remembers_a_switch() {
        let db = Db::open(&temp_dir("machines-bot")).unwrap();
        let b = bot(&db).await;
        let thread = db.create_thread(b).await.unwrap().unwrap().id;
        let nas = db
            .add_machine(
                "nas".into(),
                "h".into(),
                String::new(),
                "{}".into(),
                "1".into(),
            )
            .await
            .unwrap();
        assert_eq!(db.machine_of_thread(thread, b).await.unwrap(), HOST_ID);
        assert!(db.bot_machines(b).await.unwrap().is_empty());
        db.allow_machine(b, nas).await.unwrap();
        db.allow_machine(b, nas).await.unwrap();
        assert_eq!(db.bot_machines(b).await.unwrap(), vec![nas]);
        db.set_thread_machine(thread, Some(nas)).await.unwrap();
        assert_eq!(db.machine_of_thread(thread, b).await.unwrap(), nas);
        // the default of the Bot, for a conversation that was never switched
        let other = db.create_thread(b).await.unwrap().unwrap().id;
        db.set_setting(
            "bot.machine_default",
            crate::Target::Bot(b),
            serde_json::json!(nas.to_string()),
            "test",
        )
        .await
        .unwrap();
        assert_eq!(db.machine_of_thread(other, b).await.unwrap(), nas);
        // a removed machine is no default and no current
        db.remove_machine(nas).await.unwrap();
        assert_eq!(db.machine_of_thread(thread, b).await.unwrap(), HOST_ID);
        assert_eq!(db.machine_of_thread(other, b).await.unwrap(), HOST_ID);
    }
}
