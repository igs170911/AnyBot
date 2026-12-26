//! Whether an address is one article (answered once) or a place many posts go out from (a home page, a compose
//! page, a group, a chat), and what counts as sending something again at each.

const DAY_MS: i64 = 24 * 3600 * 1000;
/// How long the same words at a place that is no article count as sent twice by mistake.
const SLIP_MS: i64 = 10 * 60 * 1000;

/// Path pieces of a page where something new is written.
const WRITING: &[&str] = &[
    "compose", "create", "draft", "drafts", "edit", "editor", "intent", "new", "sharer", "submit",
    "wp-admin", "write",
];
/// Path pieces followed by the name of one article.
const ARTICLE: &[&str] = &[
    "article",
    "articles",
    "comments",
    "p",
    "permalink",
    "photo",
    "photos",
    "post",
    "posts",
    "question",
    "questions",
    "reel",
    "shorts",
    "status",
    "story",
    "thread",
    "threads",
    "update",
    "video",
    "videos",
];
/// Path pieces of a place that has a name or number of its own but takes many posts.
const PLACE: &[&str] = &[
    "channel", "channels", "chat", "chats", "direct", "dm", "f", "group", "groups", "inbox",
    "mail", "messages", "pages", "r", "room", "rooms", "user", "users",
];
/// Query names that say which article a page shows.
const ARTICLE_QUERY: &[&str] = &["fbid", "p", "story_fbid", "t", "tid", "topic", "v"];

/// Whether the last piece of a path reads like the name of one article: a page file, a number below something
/// else, or a title written with dashes. An account name (`@name`) is not one.
fn titled(pieces: &[&str]) -> bool {
    let Some(last) = pieces.last().filter(|l| !l.starts_with('@')) else {
        return false;
    };
    let numbered = pieces.len() > 1 && last.chars().any(|c| c.is_ascii_digit());
    numbered
        || [".html", ".htm"].iter().any(|e| last.ends_with(e))
        || last.matches('-').count() >= 3
}

/// Whether `key` (`host/path?query`, as the post log writes an address) is one article. What cannot be told is a
/// place: there only the same words are stopped, so a new post is never refused for an earlier one.
pub fn names_an_article(key: &str) -> bool {
    let (head, query) = key.split_once('?').unwrap_or((key, ""));
    let path = head.split_once('/').map_or("", |(_, p)| p).to_lowercase();
    let pieces: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if pieces.iter().any(|p| WRITING.contains(p)) {
        return false;
    }
    if pieces
        .windows(2)
        .any(|w| ARTICLE.contains(&w[0]) && !w[1].starts_with('@'))
    {
        return true;
    }
    if pieces.iter().any(|p| PLACE.contains(p)) {
        return false;
    }
    titled(&pieces)
        || query
            .split('&')
            .filter_map(|q| q.split_once('='))
            .any(|(k, v)| !v.is_empty() && ARTICLE_QUERY.contains(&k))
}

/// What counts as sending again: any words at an article, only the same words anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeat {
    /// Only an earlier post of these words counts.
    pub(crate) same_text: Option<String>,
    /// How far back an earlier post counts, in milliseconds.
    pub(crate) within_ms: i64,
}

impl Repeat {
    /// The rule for `key`: `text` is the words as the log keeps them, `keep_days` how long an answer counts.
    pub fn at(key: &str, text: &str, keep_days: i64) -> Self {
        let days = keep_days.max(1) * DAY_MS;
        // a page known only by its window title: many pages share one, so the words must match too
        let by_title = key.starts_with("title:");
        if !by_title && names_an_article(key) {
            return Self {
                same_text: None,
                within_ms: days,
            };
        }
        Self {
            same_text: Some(text.to_owned()),
            within_ms: if by_title { days } else { SLIP_MS },
        }
    }

    /// Whether this is about the same words sent a moment ago, not about an article answered before.
    pub fn is_slip(&self) -> bool {
        self.within_ms == SLIP_MS
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    // FR-br-17, INV-br-3
    #[test]
    fn places_where_new_posts_are_written_are_not_articles() {
        for key in [
            "x.com",
            "x.com/home",
            "x.com/compose/post",
            "x.com/intent/post?text=hi",
            "threads.net/@name2024",
            "facebook.com/profile.php?id=1000",
            "facebook.com/groups/123456",
            "facebook.com/messages/t/1000",
            "linkedin.com/feed",
            "dcard.tw/f/mood",
            "reddit.com/r/rust/submit",
            "a.test/wp-admin/post.php?action=edit&post=12",
            "medium.com/p/abc123/edit",
            "discord.com/channels/1/2",
            "",
        ] {
            assert!(!names_an_article(key), "{key}");
        }
    }

    // FR-br-17
    #[test]
    fn pages_that_show_one_article_are_articles() {
        for key in [
            "x.com/name/status/123",
            "threads.net/@a/post/X1",
            "instagram.com/p/AbC",
            "facebook.com/groups/123/posts/456",
            "facebook.com/permalink.php?id=1&story_fbid=2",
            "linkedin.com/feed/update/urn:li:activity:7",
            "reddit.com/r/rust/comments/abc/a_title",
            "dcard.tw/f/mood/p/255",
            "youtube.com/watch?v=abc",
            "forum.test/t/some-topic/42",
            "blog.test/a-title-of-four-words",
            "ptt.cc/bbs/Gossiping/M.1.A.html",
        ] {
            assert!(names_an_article(key), "{key}");
        }
    }

    proptest! {
        // INV-br-3
        #[test]
        fn at_a_writing_page_only_the_same_words_are_a_repeat(
            host in "[a-z]{1,8}\\.(com|net|tw)",
            before in prop::collection::vec("[a-z0-9@._-]{1,10}", 0..3),
            page in prop::sample::select(WRITING.to_vec()),
            after in prop::collection::vec("[a-z0-9-]{1,10}", 0..3),
            words in ".{0,40}",
            days in 1i64..400,
        ) {
            let mut all = vec![host];
            all.extend(before);
            all.push(page.to_owned());
            all.extend(after);
            let r = Repeat::at(&all.join("/"), &words, days);
            prop_assert!(r.is_slip());
            prop_assert_eq!(r.same_text, Some(words));
        }

        // FR-br-17
        #[test]
        fn a_numbered_status_is_answered_once_whatever_the_words(
            who in "[a-z][a-z0-9_]{12,15}",
            id in 1u64..,
            words in ".{0,40}",
        ) {
            let r = Repeat::at(&format!("x.com/{who}/status/{id}"), &words, 60);
            prop_assert_eq!(r, Repeat { same_text: None, within_ms: 60 * DAY_MS });
        }
    }
}
