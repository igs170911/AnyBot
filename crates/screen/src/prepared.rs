//! The backend that gets its driver ready first (FR-scr-21, FR-scr-24): the
//! first time it is used it finds or downloads the driver and opens it; when
//! that cannot be done it says why, and keeps saying it until it is asked to
//! try again.

use std::path::PathBuf;
use std::sync::Arc;

use anybot_tools::BoxFuture;
use tokio::sync::Mutex;

use crate::backend::{Act, App, Backend, Element, Error, NotReady, Result, Shot, Status};
use crate::frame::Frame;
use crate::provision::Provision;

/// Opens the backend that talks to the driver at a path.
pub type Opener =
    Arc<dyn Fn(PathBuf) -> std::result::Result<Arc<dyn Backend>, NotReady> + Send + Sync>;

/// A backend that is not there until its driver is.
pub struct Prepared {
    provision: Provision,
    opener: Option<Opener>,
    desktop: bool,
    state: Mutex<Option<std::result::Result<Arc<dyn Backend>, NotReady>>>,
}

impl Prepared {
    /// `desktop` says whether this machine shows one; `opener` is how the driver is spoken to, `None` while no adapter exists.
    pub fn new(provision: Provision, opener: Option<Opener>, desktop: bool) -> Self {
        Self {
            provision,
            opener,
            desktop,
            state: Mutex::new(None),
        }
    }

    async fn make(&self) -> std::result::Result<Arc<dyn Backend>, NotReady> {
        if !self.desktop {
            return Err(NotReady::new("no_desktop"));
        }
        let path = self.provision.ensure().await?;
        let open = self
            .opener
            .as_ref()
            .ok_or_else(|| NotReady::new("no_adapter"))?;
        open(path)
    }

    async fn get(&self) -> std::result::Result<Arc<dyn Backend>, NotReady> {
        let mut state = self.state.lock().await;
        if state.is_none() {
            *state = Some(self.make().await);
        }
        state
            .clone()
            .unwrap_or_else(|| Err(NotReady::new("no_driver")))
    }
}

impl Backend for Prepared {
    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            match self.get().await {
                Ok(b) => b.status().await,
                Err(n) => Status::NotReady(n),
            }
        })
    }

    fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(async move { self.get().await.map_err(Error::NotReady)?.shot().await })
    }

    fn front(&self) -> BoxFuture<'_, Result<App>> {
        Box::pin(async move { self.get().await.map_err(Error::NotReady)?.front().await })
    }

    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { self.get().await.map_err(Error::NotReady)?.act(act).await })
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        // only a desktop that is ready, and only when nobody is getting it ready now
        let state = self.state.try_lock().ok()?;
        match state.as_ref() {
            Some(Ok(b)) => b.cursor(),
            _ => None,
        }
    }

    fn act_by_person(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.get()
                .await
                .map_err(Error::NotReady)?
                .act_by_person(act)
                .await
        })
    }

    fn find(&self, name: &str) -> BoxFuture<'_, Vec<Element>> {
        let name = name.to_owned();
        Box::pin(async move {
            match self.get().await {
                Ok(b) => b.find(&name).await,
                Err(_) => Vec::new(),
            }
        })
    }

    fn live(&self) -> BoxFuture<'_, Result<Frame>> {
        Box::pin(async move { self.get().await.map_err(Error::NotReady)?.live().await })
    }

    fn live_size(&self) -> BoxFuture<'_, Option<(u32, u32)>> {
        Box::pin(async move { self.get().await.ok()?.live_size().await })
    }

    fn peek(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            let state = self.state.lock().await.clone();
            match state {
                Some(Ok(b)) => b.status().await,
                Some(Err(n)) => Status::NotReady(n),
                None if !self.desktop => Status::NotReady(NotReady::new("no_desktop")),
                None => Status::NotReady(NotReady::new("not_checked")),
            }
        })
    }

    fn recheck(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            *self.state.lock().await = None;
            self.status().await
        })
    }
}
