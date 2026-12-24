//! The pictures on web pages a Bot read, by a short name the Bot can write in an answer.

use rusqlite::{OptionalExtension, params};

use crate::Db;
use crate::error::Result;
use crate::files::sha_hex;
use crate::settings::now_ms;

/// Letters of a picture's name.
const NAME: usize = 16;

/// A picture that was on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPicture {
    /// Its address.
    pub url: String,
    /// The page it was on.
    pub page: String,
}

impl Db {
    /// Remember a picture and return its name; the same address always has the same one.
    pub async fn keep_web_picture(&self, p: WebPicture) -> Result<String> {
        let id: String = sha_hex(p.url.as_bytes()).chars().take(NAME).collect();
        let name = id.clone();
        self.write(move |c| {
            c.execute(
                "INSERT OR REPLACE INTO web_pictures (id, url, page, seen_ms) VALUES (?1, ?2, ?3, ?4)",
                params![id, p.url, p.page, now_ms()],
            )?;
            Ok(())
        })
        .await?;
        Ok(name)
    }

    /// The picture with this name.
    pub async fn web_picture(&self, id: &str) -> Result<Option<WebPicture>> {
        let id = id.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT url, page FROM web_pictures WHERE id = ?1",
                [id],
                |r| {
                    Ok(WebPicture {
                        url: r.get(0)?,
                        page: r.get(1)?,
                    })
                },
            )
            .optional()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn a_picture_is_found_by_the_name_it_was_given() {
        let db = Db::open(&temp_dir("web-pictures")).unwrap();
        let p = |url: &str| WebPicture {
            url: url.into(),
            page: "https://a.test/post".into(),
        };
        let a = db
            .keep_web_picture(p("https://a.test/1.jpg"))
            .await
            .unwrap();
        let again = db
            .keep_web_picture(p("https://a.test/1.jpg"))
            .await
            .unwrap();
        let b = db
            .keep_web_picture(p("https://a.test/2.jpg"))
            .await
            .unwrap();
        assert_eq!(a, again);
        assert_ne!(a, b);
        assert_eq!(a.len(), NAME);
        let got = db.web_picture(&a).await.unwrap();
        assert_eq!(got, Some(p("https://a.test/1.jpg")));
        assert_eq!(db.web_picture("nope").await.unwrap(), None);
    }
}
