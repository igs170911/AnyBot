//! The hands' side of following the host's version (FR-set-27): the host
//! gives each hand the program of its own version for that hand's system; a
//! hand checks the list with its own key and the program while it comes in,
//! tries it, and puts it in place.

use std::path::PathBuf;
use std::time::Duration;

use anybot_machine::{SelfUpdate, UpdateFile, UpdateSource, parse_update_piece};
use anybot_store::Db;
use anybot_tools::BoxFuture;
use anybot_update::{CURRENT, Signed, Stage};
use tokio::sync::mpsc;

/// How long a hand waits for the next piece of the program.
const PIECE_WAIT: Duration = Duration::from_secs(60);

/// The host gives its hands the program of its own version.
pub(crate) struct HandSource {
    pub db: Db,
}

impl HandSource {
    /// The release list of this host's version: the one kept from its own
    /// update, or the source's latest when that is this version.
    async fn list(&self) -> Result<(Signed, anybot_update::Release), String> {
        if let Some(kept) = super::kept_list(&self.db, CURRENT) {
            return Ok(kept);
        }
        let (signed, release) = super::check(&self.db, false)
            .await
            .map_err(|e| e.to_string())?;
        if release.version != CURRENT {
            return Err(format!(
                "the update source has {}, not this host's {CURRENT}",
                release.version
            ));
        }
        Ok((signed, release))
    }
}

impl UpdateSource for HandSource {
    fn program_for<'a>(
        &'a self,
        os: &'a str,
        arch: &'a str,
    ) -> BoxFuture<'a, Result<UpdateFile, String>> {
        Box::pin(async move {
            let (signed, release) = self.list().await?;
            let size = release.file_for(os, arch).map_err(|e| e.to_string())?.size;
            let path = super::program_for(&self.db, (&signed, &release), (os, arch))
                .await
                .map_err(|e| e.to_string())?;
            Ok(UpdateFile {
                list: signed.text,
                sig: signed.sig,
                path,
                size,
            })
        })
    }
}

/// A hand taking the update its host sent.
pub(crate) struct HandUpdate {
    /// The hand's data folder.
    pub dir: PathBuf,
    /// The running program.
    pub exe: PathBuf,
    /// The host's name (for the app around a Mac hand's program).
    pub host_name: String,
}

impl HandUpdate {
    async fn take(
        &self,
        signed: Signed,
        size: u64,
        pieces: &mut mpsc::Receiver<Vec<u8>>,
    ) -> Result<String, anybot_update::Error> {
        let release = signed.open(&anybot_update::trusted())?;
        let (os, arch) = anybot_update::platform();
        let entry = release.file_for(os, arch)?;
        if entry.size != size {
            return Err(anybot_update::Error::BadChecksum);
        }
        let updates = self.dir.join(anybot_update::DIR);
        let name = format!("anybot-{os}-{arch}");
        let mut stage = Stage::new(&updates.join(&release.version), &name, entry).await?;
        let mut got = 0u64;
        while got < size {
            let frame = tokio::time::timeout(PIECE_WAIT, pieces.recv())
                .await
                .ok()
                .flatten()
                .ok_or_else(|| anybot_update::Error::Download("the host stopped".into()))?;
            if let Some(piece) = parse_update_piece(&frame) {
                got += piece.len() as u64;
                stage.add(piece).await?;
            }
        }
        let file = stage.finish().await?;
        anybot_update::check_runs(&file, &release.version).await?;
        self.put_in_place(&file, &updates)?;
        Ok(release.version)
    }

    /// A Mac hand runs inside `AnyBot Hand.app`: the app is laid out and
    /// signed again the same way as when it paired (the permissions stay);
    /// elsewhere the program file is replaced.
    fn put_in_place(
        &self,
        file: &std::path::Path,
        updates: &std::path::Path,
    ) -> Result<(), anybot_update::Error> {
        let in_app = self
            .exe
            .components()
            .any(|c| c.as_os_str() == "AnyBot Hand.app");
        if in_app {
            return crate::hand_service::write(&self.dir, file, &self.host_name)
                .map(|_| ())
                .map_err(|e| anybot_update::Error::Replace(e.to_string()));
        }
        anybot_update::replace_exe(&self.exe, file, updates)
    }
}

impl SelfUpdate for HandUpdate {
    fn apply<'a>(
        &'a self,
        list: String,
        sig: String,
        size: u64,
        pieces: &'a mut mpsc::Receiver<Vec<u8>>,
    ) -> BoxFuture<'a, Result<String, String>> {
        Box::pin(async move {
            let signed = Signed { text: list, sig };
            self.take(signed, size, pieces)
                .await
                .map_err(|e| e.to_string())
        })
    }
}
