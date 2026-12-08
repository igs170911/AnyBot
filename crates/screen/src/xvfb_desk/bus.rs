//! The own desktop's session bus: the system's services without the desktop portal, which cannot start on a
//! desktop with no compositor of its own and made every GTK program wait 25 seconds for it before its window came up.

use std::path::{Path, PathBuf};

/// Where the system keeps the services a session bus may start.
const SERVICE_DIRS: &[&str] = &[
    "/usr/share/dbus-1/services",
    "/usr/local/share/dbus-1/services",
];

/// Whether a service file may be started on a desk's bus: everything but the portals (asking for one there
/// fails at once instead of after the bus's 25-second time-out).
pub(crate) fn keep_service(file: &str) -> bool {
    !(file.starts_with("org.freedesktop.portal.")
        || file.starts_with("org.freedesktop.impl.portal."))
}

/// The bus configuration: a session bus listening on the abstract socket `name` (a folder path can be longer than a
/// socket's name may be; only this user gets in, by the EXTERNAL check), starting only the services linked in `services`.
pub(crate) fn config(name: &str, services: &Path) -> String {
    format!(
        "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
         \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
         <busconfig>\n  <type>session</type>\n  <keep_umask/>\n  <listen>unix:abstract={}</listen>\n  \
         <auth>EXTERNAL</auth>\n  <servicedir>{}</servicedir>\n  <policy context=\"default\">\n    \
         <allow send_destination=\"*\" eavesdrop=\"true\"/>\n    <allow eavesdrop=\"true\"/>\n    \
         <allow own=\"*\"/>\n  </policy>\n</busconfig>\n",
        name,
        services.display()
    )
}

/// Write the configuration of the bus named `name` and link the services it may start under `dir`; the file's path.
pub(crate) fn prepare(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let services = dir.join("services");
    std::fs::create_dir_all(&services)?;
    for from in SERVICE_DIRS {
        let Ok(list) = std::fs::read_dir(from) else {
            continue;
        };
        for f in list.flatten() {
            let name = f.file_name();
            let Some(name) = name.to_str() else { continue };
            let to = services.join(name);
            if keep_service(name) && !to.exists() {
                std::os::unix::fs::symlink(f.path(), to)?;
            }
        }
    }
    let conf = dir.join("bus.conf");
    std::fs::write(&conf, config(name, &services))?;
    Ok(conf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portals_are_left_out_and_everything_else_stays() {
        assert!(!keep_service("org.freedesktop.portal.Desktop.service"));
        assert!(!keep_service(
            "org.freedesktop.impl.portal.desktop.gnome.service"
        ));
        assert!(keep_service("org.a11y.Bus.service"));
        assert!(keep_service("ca.desrt.dconf.service"));
    }

    #[test]
    fn the_configuration_listens_on_its_own_name_and_starts_only_its_own_services() {
        let c = config("anybot-desk90-1", Path::new("/d/services"));
        assert!(c.contains("<listen>unix:abstract=anybot-desk90-1</listen>"));
        assert!(c.contains("<servicedir>/d/services</servicedir>"));
        assert!(!c.contains("standard_session_servicedirs"));
    }

    #[test]
    fn prepare_links_the_kept_services_and_writes_the_configuration() {
        let dir = anybot_store::scratch::path("screen-tests", "desk-bus");
        let _ = std::fs::remove_dir_all(&dir);
        let conf = prepare(&dir, "t").unwrap();
        assert!(
            std::fs::read_to_string(&conf)
                .unwrap()
                .contains("<busconfig>")
        );
        let linked: Vec<String> = std::fs::read_dir(dir.join("services"))
            .unwrap()
            .flatten()
            .filter_map(|f| f.file_name().to_str().map(str::to_owned))
            .collect();
        assert!(linked.iter().all(|n| keep_service(n)), "{linked:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
