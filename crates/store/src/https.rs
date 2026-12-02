//! Certificates for https: the PEM of each one; its private key is a sealed secret.

use rusqlite::{OptionalExtension, params};

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// Which certificate a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertRole {
    /// AnyBot's own certificate authority; devices trust this one.
    Root,
    /// The certificate the server shows, signed by the root.
    Site,
    /// One the user uploaded; used instead of the site certificate.
    Custom,
}

impl CertRole {
    fn name(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Site => "site",
            Self::Custom => "custom",
        }
    }
}

/// A stored certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertRow {
    /// The certificate (chain) as PEM.
    pub cert_pem: String,
    /// Id of the secret holding the private key PEM.
    pub key_secret_id: i64,
    /// JSON list of the names it was issued for (or its common name, for the root).
    pub names_json: String,
    /// When it stops being valid, in milliseconds since the epoch.
    pub expires_ms: i64,
}

impl Db {
    /// The certificate stored for `role`.
    pub async fn get_cert(&self, role: CertRole) -> Result<Option<CertRow>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT cert_pem, key_secret_id, names_json, expires_ms FROM https_certs WHERE role = ?1",
                [role.name()],
                |r| {
                    Ok(CertRow {
                        cert_pem: r.get(0)?,
                        key_secret_id: r.get(1)?,
                        names_json: r.get(2)?,
                        expires_ms: r.get(3)?,
                    })
                },
            )
            .optional()?)
        })
        .await
    }

    /// Store `row` as the certificate for `role`; the old one's key secret is deleted.
    pub async fn put_cert(&self, role: CertRole, row: CertRow) -> Result<()> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let old = old_secret(&tx, role)?;
            tx.execute(
                "INSERT INTO https_certs (role, cert_pem, key_secret_id, names_json, expires_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (role) DO UPDATE SET cert_pem = ?2, key_secret_id = ?3,
                   names_json = ?4, expires_ms = ?5, updated_ms = ?6",
                params![
                    role.name(),
                    row.cert_pem,
                    row.key_secret_id,
                    row.names_json,
                    row.expires_ms,
                    now_ms()
                ],
            )?;
            if let Some(id) = old.filter(|id| *id != row.key_secret_id) {
                tx.execute("DELETE FROM secrets WHERE id = ?1", [id])?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Forget the certificate for `role` and its key. Returns whether there was one.
    pub async fn delete_cert(&self, role: CertRole) -> Result<bool> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let Some(id) = old_secret(&tx, role)? else {
                return Ok(false);
            };
            tx.execute("DELETE FROM https_certs WHERE role = ?1", [role.name()])?;
            tx.execute("DELETE FROM secrets WHERE id = ?1", [id])?;
            tx.commit()?;
            Ok(true)
        })
        .await
    }
}

fn old_secret(tx: &rusqlite::Transaction<'_>, role: CertRole) -> Result<Option<i64>> {
    Ok(tx
        .query_row(
            "SELECT key_secret_id FROM https_certs WHERE role = ?1",
            [role.name()],
            |r| r.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::test_support::temp_dir;
    use crate::{FileSource, Vault};

    #[tokio::test]
    async fn put_replace_delete_drops_old_key() {
        let dir = temp_dir("https-certs");
        let db = Db::open(&dir).unwrap();
        let vault = Vault::new(Arc::new(FileSource::new(&dir)));
        let k1 = vault.put(&db, "k1", "key-one").await.unwrap();
        let row = |id| CertRow {
            cert_pem: "pem".to_owned(),
            key_secret_id: id,
            names_json: "[]".to_owned(),
            expires_ms: 5,
        };
        db.put_cert(CertRole::Site, row(k1)).await.unwrap();
        let k2 = vault.put(&db, "k2", "key-two").await.unwrap();
        db.put_cert(CertRole::Site, row(k2)).await.unwrap();
        assert!(vault.reveal_for_request(&db, k1).await.unwrap().is_none());
        let got = db.get_cert(CertRole::Site).await.unwrap().unwrap();
        assert_eq!(got.key_secret_id, k2);
        assert!(db.delete_cert(CertRole::Site).await.unwrap());
        assert!(!db.delete_cert(CertRole::Site).await.unwrap());
        assert!(vault.reveal_for_request(&db, k2).await.unwrap().is_none());
    }
}
