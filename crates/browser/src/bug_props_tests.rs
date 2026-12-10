//! Property tests that keep the fixed browser bugs fixed (#689): each class of input a past bug was about.

use crate::send::post_key;
use proptest::prelude::*;

fn tracking_pair() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z0-9]{1,6}".prop_map(|v| format!("utm_{v}=x")),
        Just("fbclid=1".to_owned()),
        Just("gclid=z".to_owned()),
        Just("ref=home".to_owned()),
        Just("mc_cid=9".to_owned()),
    ]
}

fn real_pair() -> impl Strategy<Value = (String, String)> {
    ("[a-z]{1,2}", "[0-9]{1,3}").prop_filter("not a tracking name", |(k, _)| k != "ref")
}

proptest! {
    // bug: 5dab13ed
    #[test]
    fn tracking_parameters_never_change_which_article_it_is(
        real in proptest::collection::btree_map("[a-z]{1,2}", "[0-9]{1,3}", 0..4),
        noise in proptest::collection::vec(tracking_pair(), 0..4),
        at in 0usize..5,
    ) {
        prop_assume!(!real.contains_key("ref"));
        let clean: Vec<String> = real.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut mixed = clean.clone();
        let at = at.min(mixed.len());
        for (i, n) in noise.iter().enumerate() {
            mixed.insert((at + i).min(mixed.len()), n.clone());
        }
        let url = |q: &[String]| if q.is_empty() { "https://a.test/v".to_owned() } else { format!("https://a.test/v?{}", q.join("&")) };
        prop_assert_eq!(post_key(&url(&clean)), post_key(&url(&mixed)));
    }

    // bug: 5dab13ed
    #[test]
    fn the_order_of_real_parameters_does_not_matter(
        pairs in proptest::collection::btree_map("[a-z]{1,2}", "[0-9]{1,3}", 1..5),
    ) {
        prop_assume!(!pairs.contains_key("ref"));
        let fwd: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut rev = fwd.clone();
        rev.reverse();
        prop_assert_eq!(
            post_key(&format!("https://a.test/v?{}", fwd.join("&"))),
            post_key(&format!("https://a.test/v?{}", rev.join("&")))
        );
    }

    // bug: 5dab13ed
    #[test]
    fn a_different_real_value_is_another_article((k, v) in real_pair(), w in "[0-9]{1,3}") {
        prop_assume!(v != w);
        prop_assert_ne!(
            post_key(&format!("https://a.test/v?{k}={v}")),
            post_key(&format!("https://a.test/v?{k}={w}"))
        );
    }
}
