//! Memory shared with the X server (MIT-SHM), so a picture of the desktop is not sent through the socket: at 4K that
//! alone takes longer than two pictures of a smooth video.

use std::collections::VecDeque;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::Arc;

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shm::{self, ConnectionExt as _, Seg};
use x11rb::protocol::xproto::{ImageFormat, Window};
use x11rb::rust_connection::RustConnection;

/// How many pictures are in use at once: the one being encoded, and the one before it, which it is compared with.
const GIVEN: usize = 2;

/// The memory, kept from one picture to the next.
pub(super) struct Kept {
    seg: Seg,
    file: File,
    size: u32,
    /// The pictures given last: one nobody looks at any more is written over, as new memory for each costs as long
    /// as copying it does.
    given: VecDeque<Arc<Vec<u8>>>,
}

impl Kept {
    /// A copy of what the server put in the memory.
    fn read(&mut self) -> Option<Arc<Vec<u8>>> {
        let old = if self.given.len() < GIVEN {
            None
        } else {
            self.given.pop_front()
        };
        let mut px = old
            .and_then(|a| Arc::try_unwrap(a).ok())
            .unwrap_or_else(|| vec![0; self.size as usize]);
        self.file.read_exact_at(&mut px, 0).ok()?;
        let px = Arc::new(px);
        self.given.push_back(px.clone());
        Some(px)
    }
}

/// The memory shared with one server.
#[derive(Default)]
pub(super) enum Shared {
    #[default]
    Unasked,
    Kept(Kept),
    /// This server shares none (it is on another computer, or too old).
    None,
}

impl Shared {
    /// The `w`×`h` pixels (four bytes each) of `root`; `None` when they cannot be had this way.
    pub(super) fn copy(
        &mut self,
        conn: &RustConnection,
        root: Window,
        (w, h): (u16, u16),
    ) -> Option<Arc<Vec<u8>>> {
        if matches!(self, Self::None) {
            return None;
        }
        let px = self.try_copy(conn, root, (w, h));
        if px.is_none() {
            *self = Self::None;
        }
        px
    }

    fn try_copy(
        &mut self,
        conn: &RustConnection,
        root: Window,
        (w, h): (u16, u16),
    ) -> Option<Arc<Vec<u8>>> {
        let size = u32::from(w) * u32::from(h) * 4;
        if !matches!(self, Self::Kept(k) if k.size == size) {
            if let Self::Kept(old) = self {
                conn.shm_detach(old.seg).ok()?;
            }
            *self = Self::Kept(share(conn, size)?);
        }
        let Self::Kept(kept) = self else { return None };
        let format = u8::from(ImageFormat::Z_PIXMAP);
        let got = conn
            .shm_get_image(root, 0, 0, w, h, !0, format, kept.seg, 0)
            .ok()?
            .reply()
            .ok()?;
        if got.size != size {
            return None;
        }
        kept.read()
    }
}

/// `size` bytes the server makes and shares with us.
fn share(conn: &RustConnection, size: u32) -> Option<Kept> {
    conn.extension_information(shm::X11_EXTENSION_NAME).ok()??;
    let version = conn.shm_query_version().ok()?.reply().ok()?;
    if (version.major_version, version.minor_version) < (1, 2) {
        return None;
    }
    let seg = conn.generate_id().ok()?;
    let made = conn
        .shm_create_segment(seg, size, false)
        .ok()?
        .reply()
        .ok()?;
    Some(Kept {
        seg,
        file: File::from(made.shm_fd),
        size,
        given: VecDeque::new(),
    })
}

#[cfg(test)]
mod tests {
    use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _};

    use super::super::watch::tests::own_server;
    use super::*;

    #[test]
    #[ignore = "starts its own Xvfb; make check-all"]
    fn real_xvfb_a_shared_picture_is_the_one_the_socket_gives_and_its_memory_is_used_again() {
        let (_server, x) = own_server(86);
        let mut shared = Shared::default();
        let mut old: Vec<*const u8> = Vec::new();
        // the size changes on the way, as when the person changes the resolution
        for (i, size) in [(640u16, 480u16), (640, 480), (640, 480), (320, 200)]
            .into_iter()
            .enumerate()
        {
            let colour = 0x0010_2030 * u32::try_from(i + 1).unwrap();
            let paint = ChangeWindowAttributesAux::new().background_pixel(colour);
            x.conn.change_window_attributes(x.root, &paint).unwrap();
            x.conn.clear_area(false, x.root, 0, 0, 0, 0).unwrap();
            let px = shared.copy(&x.conn, x.root, size).unwrap();
            let plain = x
                .conn
                .get_image(ImageFormat::Z_PIXMAP, x.root, 0, 0, size.0, size.1, !0)
                .unwrap()
                .reply()
                .unwrap();
            assert!(*px == plain.data, "picture {i} differs");
            assert_eq!(px[..3], colour.to_le_bytes()[..3]);
            old.push(px.as_ptr());
        }
        assert_eq!(
            old[0], old[2],
            "nobody looked at the first picture any more"
        );
        assert_ne!(old[0], old[1], "the one before is still compared with");
    }

    #[test]
    #[ignore = "starts its own Xvfb; make check-all"]
    fn real_xvfb_what_cannot_be_shared_is_not_asked_for_again() {
        let (_server, x) = own_server(85);
        let mut shared = Shared::default();
        // no window has the number 1
        assert!(shared.copy(&x.conn, 1, (10, 10)).is_none());
        assert!(shared.copy(&x.conn, x.root, (10, 10)).is_none());
    }
}
