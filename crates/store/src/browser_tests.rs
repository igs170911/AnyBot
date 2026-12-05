//! Tests of the browser profile tables.

use crate::Db;
use crate::test_support::temp_dir;

fn db(name: &str) -> Db {
    Db::open(&temp_dir(name)).unwrap()
}

// FR-br-2
#[tokio::test]
async fn a_bot_gets_its_own_profile_the_first_time_and_keeps_it() {
    let db = db("br-own");
    let a = db.default_browser_profile(1, "Ann").await.unwrap();
    assert_eq!(a.name, "Ann");
    assert_eq!(db.default_browser_profile(1, "Other").await.unwrap(), a);
    let b = db.default_browser_profile(2, "Bob").await.unwrap();
    assert_ne!(a.id, b.id);
    assert_eq!(db.bot_browser_profiles(2).await.unwrap(), vec![b]);
}

// FR-br-2
#[tokio::test]
async fn a_bot_may_only_use_the_profiles_given_to_it() {
    let db = db("br-assign");
    let own = db.default_browser_profile(1, "Ann").await.unwrap();
    let shop = db.create_browser_profile("  Shop  ").await.unwrap();
    assert_eq!(shop.name, "Shop");
    assert!(db.bot_browser_profiles(1).await.unwrap().len() == 1);
    assert!(
        db.set_browser_profile_bots(shop.id, vec![1, 2])
            .await
            .unwrap()
    );
    let mine = db.bot_browser_profiles(1).await.unwrap();
    assert_eq!(
        mine,
        vec![own.clone(), shop.clone()],
        "the default stays first"
    );
    // Bot 2 had none: the given one is its default
    assert_eq!(
        db.bot_browser_profiles(2).await.unwrap(),
        vec![shop.clone()]
    );
    let uses = db.browser_profile_uses().await.unwrap();
    assert_eq!(uses[1].bots, vec![1, 2]);
    // taking it away from Bot 1 leaves its own profile
    assert!(db.set_browser_profile_bots(shop.id, vec![2]).await.unwrap());
    assert_eq!(db.bot_browser_profiles(1).await.unwrap(), vec![own]);
    assert!(!db.set_browser_profile_bots(999, vec![1]).await.unwrap());
}

#[tokio::test]
async fn taking_away_the_default_makes_another_profile_the_default() {
    let db = db("br-default");
    let own = db.default_browser_profile(1, "Ann").await.unwrap();
    let shop = db.create_browser_profile("Shop").await.unwrap();
    db.set_browser_profile_bots(shop.id, vec![1]).await.unwrap();
    db.set_browser_profile_bots(own.id, vec![]).await.unwrap();
    assert_eq!(db.bot_browser_profiles(1).await.unwrap(), vec![shop]);
    assert_eq!(
        db.default_browser_profile(1, "x").await.unwrap().name,
        "Shop"
    );
}

#[tokio::test]
async fn a_profile_needs_a_name_of_reasonable_length() {
    let db = db("br-name");
    assert!(db.create_browser_profile("   ").await.is_err());
    assert!(db.create_browser_profile(&"x".repeat(61)).await.is_err());
}

// #532: deleting a Bot deletes the profiles only it uses, and keeps the shared ones
#[tokio::test]
async fn a_deleted_bots_own_profiles_go_and_shared_ones_stay() {
    let db = db("br-delete");
    let own = db.default_browser_profile(1, "Ann").await.unwrap();
    let shared = db.create_browser_profile("Shop").await.unwrap();
    assert!(
        db.set_browser_profile_bots(shared.id, vec![1, 2])
            .await
            .unwrap()
    );
    let bob = db.default_browser_profile(2, "Bob").await.unwrap();
    assert_eq!(
        db.delete_own_browser_profiles(1).await.unwrap(),
        vec![own.id]
    );
    let left: Vec<i64> = db
        .browser_profile_uses()
        .await
        .unwrap()
        .iter()
        .map(|u| u.profile.id)
        .collect();
    assert_eq!(left, vec![shared.id]);
    let uses = db.browser_profile_uses().await.unwrap();
    assert_eq!(uses[0].bots, vec![2]);
    // Bob kept the shared profile as its default, not a new one
    assert_eq!(
        db.default_browser_profile(2, "Bob").await.unwrap().id,
        bob.id
    );
    assert_eq!(
        db.delete_own_browser_profiles(1).await.unwrap(),
        Vec::<i64>::new()
    );
    // #554: on a hand, the Bots that have a profile are listed to keep only the host's
    assert_eq!(db.browser_profile_bots().await.unwrap(), vec![2]);
}
