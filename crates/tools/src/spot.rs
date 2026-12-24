//! What the person pressed or typed into while showing the Bot how something is done: told by the browser
//! or the screen, written down by the skills.

/// Whether a place takes text, and whether the text may be written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Field {
    /// No field.
    #[default]
    None,
    /// A field whose text may be written down.
    Open,
    /// A password, a card number, a code: its text is never written down.
    Secret,
    /// It cannot be told which field this is, so the text is not written down either.
    Unknown,
}

/// One place on a page or a screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spot {
    /// `button`, `link`, `input`…
    pub role: String,
    /// What it is called on the page.
    pub name: String,
    /// More words about a field (its technical name), only to tell whether it is secret.
    pub hint: String,
    /// The page or the program it is in.
    pub place: String,
    pub field: Field,
    /// What the field holds now; only of an [`Field::Open`] one.
    pub value: Option<String>,
}

impl Spot {
    /// A place nothing is known of.
    pub fn unknown() -> Self {
        Self {
            field: Field::Unknown,
            ..Self::default()
        }
    }

    /// Whether this is the same place as `other`, whatever it holds now.
    pub fn same(&self, other: &Self) -> bool {
        (&self.role, &self.name, &self.hint, &self.place)
            == (&other.role, &other.name, &other.hint, &other.place)
    }
}
