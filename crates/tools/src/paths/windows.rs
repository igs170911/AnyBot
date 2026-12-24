//! Windows paths made plain, so one file has one spelling for the gate to judge: `/` between the names, a
//! drive in front, and none of the other ways Windows takes the same path (`\\?\C:\x`, `C:x`, `\x`,
//! `\\localhost\C$\x`, `x::$DATA`, `x.`). Text only; the file tools open what comes out.

/// `raw` as `C:/a/b` (or `//server/share/a` for a share): `~` and paths without a drive are taken from
/// `home`, relative ones from `work`.
pub(super) fn plain(raw: &str, home: &str, work: &str) -> String {
    let raw = undecorated(raw);
    let full = if raw == "~" || raw.starts_with("~/") {
        format!("{}{}", undecorated(home), &raw[1..])
    } else if raw.starts_with("//") || drive(&raw).is_some() {
        raw
    } else if raw.starts_with('/') {
        let home = undecorated(home);
        let root = drive(&home).map_or("C:", |_| &home[..2]);
        format!("{root}{raw}")
    } else {
        format!("{}/{raw}", undecorated(work))
    };
    let full = local_share(&full).unwrap_or(full);
    let (root, rest) = split_root(&full);
    let mut names: Vec<&str> = Vec::new();
    for part in rest.split('/') {
        match part {
            ".." => {
                names.pop();
            }
            _ => names.extend(name(part)),
        }
    }
    format!("{root}/{}", names.join("/"))
}

/// `/` for `\`, and no `\\?\` or `\\.\` in front.
fn undecorated(path: &str) -> String {
    let p = path.trim().replace('\\', "/");
    let Some(rest) = p.strip_prefix("//?/").or_else(|| p.strip_prefix("//./")) else {
        return p;
    };
    match rest.get(..4) {
        Some(unc) if unc.eq_ignore_ascii_case("UNC/") => format!("//{}", &rest[4..]),
        _ => rest.to_owned(),
    }
}

/// The letter of `C:` at the start.
fn drive(path: &str) -> Option<char> {
    let mut c = path.chars();
    let letter = c.next().filter(char::is_ascii_alphabetic)?;
    (c.next() == Some(':')).then_some(letter)
}

/// `//host/C$/x` is the disk C of a computer: taken as this one's, whichever name it is called by.
fn local_share(path: &str) -> Option<String> {
    let (_, share) = path.strip_prefix("//")?.split_once('/')?;
    let letter = share.chars().next().filter(char::is_ascii_alphabetic)?;
    let rest = share[1..].strip_prefix('$')?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{letter}:{rest}"))
}

/// The drive (`C:`) or share (`//server/share`) of a full path, and what follows it.
fn split_root(path: &str) -> (String, &str) {
    if let Some(letter) = drive(path) {
        return (format!("{}:", letter.to_ascii_uppercase()), &path[2..]);
    }
    let body = path.trim_start_matches('/');
    let end = body
        .match_indices('/')
        .nth(1)
        .map_or(body.len(), |(at, _)| at);
    (format!("//{}", &body[..end]), &body[end..])
}

/// One name the way Windows stores it: no stream (`x:y`), no dots or spaces at the end; `None` when nothing is left.
fn name(part: &str) -> Option<&str> {
    let n = part.split(':').next().unwrap_or(part);
    let n = n.trim_end_matches(['.', ' ']);
    (!n.is_empty()).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn p(raw: &str) -> String {
        plain(raw, r"C:\Users\u", r"C:\Users\u\AnyBot\B")
    }

    // INV-path-4
    #[test]
    fn every_spelling_of_a_file_is_the_same_path() {
        for raw in [
            r"~\.ssh\id_rsa",
            "~/.ssh/id_rsa",
            r"C:\Users\u\.ssh\id_rsa",
            r"c:/Users/u//.ssh/./id_rsa",
            r"C:Users\u\.ssh\id_rsa",
            r"\Users\u\.ssh\id_rsa",
            r"\\?\C:\Users\u\.ssh\id_rsa",
            r"\\.\C:\Users\u\.ssh\id_rsa",
            r"\\localhost\C$\Users\u\.ssh\id_rsa",
            r"\\?\UNC\127.0.0.1\c$\Users\u\.ssh\id_rsa",
            r"..\..\.ssh\id_rsa",
            r"~\.ssh.\id_rsa::$DATA",
            r"~\.ssh \id_rsa. ",
        ] {
            assert_eq!(p(raw), "C:/Users/u/.ssh/id_rsa", "{raw}");
        }
    }

    #[test]
    fn other_drives_and_shares_stay_themselves() {
        assert_eq!(p(r"D:\x\..\y"), "D:/y");
        assert_eq!(p(r"\\nas\photos\a\..\b"), "//nas/photos/b");
        assert_eq!(p(r"\\nas\photos\..\..\x"), "//nas/photos/x");
        assert_eq!(p(r"C:\..\..\Windows"), "C:/Windows");
        assert_eq!(p("a/b.txt"), "C:/Users/u/AnyBot/B/a/b.txt");
        assert_eq!(p("~"), "C:/Users/u");
    }

    proptest! {
        // INV-path-4: whatever is written, the path has a root, and no `\`, `.`, `..` or stream is left in it
        #[test]
        fn whatever_is_written_comes_out_plain_and_stays_as_it_is(raw in r"[a-cC$?:~./\\ é-]{0,24}") {
            let got = p(&raw);
            let rest = match got.strip_prefix("//") {
                Some(share) => share.to_owned(),
                None => {
                    prop_assert!(drive(&got).is_some() && got.as_bytes()[2] == b'/', "{got}");
                    got[2..].to_owned()
                }
            };
            prop_assert!(!got.contains('\\'), "{got}");
            if !got.starts_with("//") {
                prop_assert!(!rest.contains(':'), "{got}");
                prop_assert!(rest.split('/').all(|n| n != "." && n != ".."), "{got}");
                prop_assert_eq!(p(&got), got.trim_end().to_owned());
            }
        }
    }
}
