//! Starting a program: the one asked for or, when this computer has none of that name, the one that stands in for it.

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{FRONT_EVERY, is_browser, mac_app_name, not_installed, other_browsers};
use crate::backend::{Act, Error, Result};
use crate::native::Native;

/// What a program is to open.
#[derive(Clone, Copy)]
struct Page<'a> {
    file: Option<&'a str>,
    /// In a window of its own (a browser).
    new_window: bool,
    /// Whose profile of the browser it goes into, when the browser has one of that name.
    profile: Option<&'a str>,
}

/// Tell the driver what `program` is to open: in a window of its own when that is asked of a browser, and in the
/// profile asked for when the browser has it.
fn opening(args: &mut serde_json::Value, program: &str, page: Page<'_>, home: &Path) {
    let apart = page.new_window && is_browser(program);
    let mut words: Vec<String> = Vec::new();
    // a Mac's running browser is given a page for a tab, not arguments: the window in front has the profile already
    if let Some(who) = page.profile.filter(|_| apart || cfg!(target_os = "linux"))
        && let Some(folder) = crate::profiles::named(home, program, who)
    {
        words.push(format!("--profile-directory={folder}"));
    }
    if apart {
        words.push("--new-window".to_owned());
    }
    words.extend(page.file.map(str::to_owned));
    if !words.is_empty() {
        args["additional_arguments"] = json!(words);
    }
    // a Mac hands arguments only to a program it starts: the second copy gives them to the one running, and ends
    if apart && cfg!(target_os = "macos") {
        args["creates_new_application_instance"] = json!(true);
    }
}

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

impl Native {
    /// Do an [`Act::OpenApp`].
    pub(super) async fn open_as(&self, act: Act) -> Result<()> {
        let Act::OpenApp {
            name,
            file,
            new_window,
            profile,
        } = act
        else {
            return Ok(());
        };
        let page = Page {
            file: file.as_deref(),
            new_window,
            profile: profile.as_deref(),
        };
        self.open_app(&name, page).await
    }

    async fn open_app(&self, name: &str, page: Page<'_>) -> Result<()> {
        let name = if cfg!(target_os = "macos") {
            mac_app_name(name)
        } else {
            name
        };
        let first = self.launch(name, page).await;
        // a browser asked for by a name this computer does not have ("chromium" where Chrome is installed): the
        // browser that is there, rather than failing the whole job
        let Err(Error::Failed(why)) = &first else {
            return first;
        };
        if !not_installed(why) {
            return first;
        }
        let alternatives = other_browsers(name);
        for other in &alternatives {
            if self.launch(other, page).await.is_ok() {
                return Ok(());
            }
        }
        if !alternatives.is_empty() {
            return first;
        }
        // a guessed name ("gnome-calculator", "計算機"): the program this computer has for it, or the ones to choose from
        let apps = tokio::task::spawn_blocking(crate::apps::installed)
            .await
            .unwrap_or_default();
        match crate::apps::find(name, &apps) {
            crate::apps::Found::One(app) => self.launch_path(&app.launch, page).await,
            crate::apps::Found::Many(names) => {
                Err(Error::Failed(crate::words::apps_to_choose(name, &names)))
            }
            crate::apps::Found::Nothing(names) if !names.is_empty() => {
                Err(Error::Failed(crate::words::no_such_app(name, &names)))
            }
            crate::apps::Found::Nothing(_) => first,
        }
    }

    /// Start the program by the command its description gives (`nautilus --new-window`).
    async fn launch_path(&self, launch: &str, page: Page<'_>) -> Result<()> {
        // a Mac's app is started by its name
        if cfg!(target_os = "macos") {
            return self.launch(launch, page).await;
        }
        let mut args = json!({"launch_path": launch});
        opening(&mut args, launch, page, &home());
        self.start(args).await
    }

    async fn launch(&self, name: &str, page: Page<'_>) -> Result<()> {
        let mut args = json!({"name": name});
        opening(&mut args, name, page, &home());
        self.start(args).await
    }

    /// Have the driver start a program, until it says so or another window is in front, whichever is first: a program
    /// that hands over to the copy already running shows its page at once, while the driver waits eight seconds more
    /// for a window of the one it started. The driver finishes on a conversation of its own.
    async fn start(&self, args: serde_json::Value) -> Result<()> {
        let before = self.front_app().await.ok();
        let cua = self.cua.twin();
        let mut started = tokio::spawn(async move { cua.call("launch_app", args).await });
        loop {
            tokio::select! {
                done = &mut started => return match done {
                    Ok(Ok(_)) => Ok(()),
                    Ok(Err(Error::Failed(why))) if why.contains("could not be confirmed") => Ok(()),
                    Ok(Err(e)) => Err(e),
                    Err(e) => Err(Error::Failed(e.to_string())),
                },
                () = tokio::time::sleep(FRONT_EVERY) => {
                    let now = self.front_app().await.ok();
                    if before.is_some() && now.is_some() && now != before {
                        return Ok(());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home folder whose Chrome has a profile for the Bot called Ghost.
    fn home_with_ghost() -> PathBuf {
        let home = anybot_store::scratch::path("screen-tests", "launch");
        let settings = if cfg!(target_os = "macos") {
            "Library/Application Support/Google/Chrome"
        } else {
            ".config/google-chrome"
        };
        std::fs::create_dir_all(home.join(settings)).unwrap();
        let state = json!({"profile": {"info_cache": {"Profile 3": {"name": "Ghost"}}}});
        std::fs::write(home.join(settings).join("Local State"), state.to_string()).unwrap();
        home
    }

    // INV-screen-15
    #[test]
    fn a_bots_page_opens_apart_and_in_its_own_profile() {
        let home = home_with_ghost();
        let words = |program: &str, who: Option<&str>, new_window: bool| {
            let page = Page {
                file: Some("https://a.example"),
                new_window,
                profile: who,
            };
            let mut args = json!({});
            opening(&mut args, program, page, &home);
            args["additional_arguments"].clone()
        };
        let own = json!([
            "--profile-directory=Profile 3",
            "--new-window",
            "https://a.example"
        ]);
        assert_eq!(words("google-chrome", Some("Ghost"), true), own);
        // a Bot without one, and a browser that has none of that name
        let any = json!(["--new-window", "https://a.example"]);
        assert_eq!(words("google-chrome", Some("Sunny"), true), any);
        assert_eq!(words("chromium", Some("Ghost"), true), any);
        assert_eq!(words("google-chrome", None, true), any);
        // another program is given the file and nothing else
        assert_eq!(
            words("gedit", Some("Ghost"), true),
            json!(["https://a.example"])
        );
    }

    #[test]
    fn a_program_with_nothing_to_open_is_given_no_words() {
        let page = Page {
            file: None,
            new_window: true,
            profile: None,
        };
        let mut args = json!({"name": "gedit"});
        opening(&mut args, "gedit", page, Path::new("/nowhere"));
        assert_eq!(args, json!({"name": "gedit"}));
    }
}
