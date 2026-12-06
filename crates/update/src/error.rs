//! Why an update could not go on; each has a code the web page translates.

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// No update source is set.
    #[error("no update source is set")]
    NoSource,
    /// The release list or a file could not be fetched.
    #[error("could not download: {0}")]
    Download(String),
    /// The signature does not match any key this program trusts.
    #[error("the release list is not signed by AnyBot")]
    BadSignature,
    /// The release list is not what it should be.
    #[error("the release list cannot be read: {0}")]
    BadList(String),
    /// The release has no file for this system.
    #[error("the release has no program for {0}")]
    NoFile(String),
    /// More bytes than the list says, or than any program could be.
    #[error("the file is larger than it should be")]
    TooBig,
    /// The bytes are not the ones the list names.
    #[error("the file is not the one in the release list")]
    BadChecksum,
    /// The downloaded program does not run here, or says another version.
    #[error("the new program does not start: {0}")]
    WontRun(String),
    /// The program could not be put in place.
    #[error("cannot replace the program: {0}")]
    Replace(String),
}

impl Error {
    /// The code of the API error (`err.update_<code>` on the web page).
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoSource => "update_no_source",
            Self::Download(_) => "update_download",
            Self::BadSignature => "update_bad_signature",
            Self::BadList(_) => "update_bad_list",
            Self::NoFile(_) => "update_no_file",
            Self::TooBig => "update_too_big",
            Self::BadChecksum => "update_bad_checksum",
            Self::WontRun(_) => "update_wont_run",
            Self::Replace(_) => "update_replace",
        }
    }

    /// The detail to show after the sentence, when there is one.
    pub fn detail(&self) -> String {
        match self {
            Self::Download(w)
            | Self::BadList(w)
            | Self::NoFile(w)
            | Self::WontRun(w)
            | Self::Replace(w) => w.clone(),
            _ => String::new(),
        }
    }
}

/// An update result.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_its_own_code_and_keeps_the_detail() {
        let all = [
            Error::NoSource,
            Error::Download("x".into()),
            Error::BadSignature,
            Error::BadList("x".into()),
            Error::NoFile("x".into()),
            Error::TooBig,
            Error::BadChecksum,
            Error::WontRun("x".into()),
            Error::Replace("x".into()),
        ];
        let mut codes: Vec<&str> = all.iter().map(Error::code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), all.len());
        assert_eq!(Error::Download("HTTP 404".into()).detail(), "HTTP 404");
        assert_eq!(Error::TooBig.detail(), "");
        assert!(Error::BadChecksum.to_string().contains("release list"));
    }
}
