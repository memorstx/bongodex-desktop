//! Goes through the whole life of the app against a local bongodex server and a pretend game.
//! Needs BONGODEX_TEST_ORIGIN, and BONGODEX_TEST_COOKIE and BONGODEX_TEST_STEAM_ID of an invited account:
//! `cargo test -p bongodex-core --test server -- --ignored`

use bongodex_core::{
    api::{steam_account, ApiError, LinkPoll},
    engine::{Activity, Engine, TICK},
    game::RawValue,
    platform::Platform,
    taps::Taps,
};
use std::{
    env, fs,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Pretend(Arc<Mutex<(bool, Duration, &'static str, Option<u32>)>>);

impl Platform for Pretend {
    fn game_running(&self) -> bool {
        self.0.lock().unwrap().0
    }
    fn steam_account(&self) -> Option<u32> {
        self.0.lock().unwrap().3
    }
    fn idle_for(&self) -> Duration {
        self.0.lock().unwrap().1
    }
    fn computer_name(&self) -> Option<String> {
        Some("TEST-PC".into())
    }
    fn game_settings(&self) -> Option<Vec<(String, RawValue)>> {
        let equipped = self.0.lock().unwrap().2;
        Some(vec![
            ("EQUIPPED_ITEMS_3_h1".into(), RawValue::Text(equipped.into())),
            ("Favorite_599_h2".into(), RawValue::Number(1)),
        ])
    }
    fn taps(&self, _: u32) -> Option<Taps> {
        Some(Taps { total: 900, spent: 400 })
    }
}

#[test]
#[ignore = "needs a local bongodex server"]
fn links_records_sends_and_disconnects() {
    let origin = env::var("BONGODEX_TEST_ORIGIN").unwrap();
    let folder = env::temp_dir().join(format!("bongodex-server-test-{}", std::process::id()));
    let game = Pretend(Arc::new(Mutex::new((true, Duration::ZERO, "[599,766]", steam_account(Some(&env::var("BONGODEX_TEST_STEAM_ID").unwrap()))))));
    let open = || Engine::new(&origin, Box::new(game.clone()), folder.join("state.json"));
    let engine = open();
    let approve = |engine: &Engine| {
        let link = engine.start_link().unwrap();
        assert!(matches!(engine.poll_link(&link.device_code), Ok(LinkPoll::Pending)));
        let approved = ureq::post(format!("{origin}/api/desktop/link/approve"))
            .header("Cookie", env::var("BONGODEX_TEST_COOKIE").unwrap())
            .header("Origin", &origin)
            .send_json(serde_json::json!({ "code": link.user_code }))
            .unwrap();
        assert_eq!(approved.status(), 200);
        engine.poll_link(&link.device_code).unwrap()
    };

    engine.register().unwrap();
    assert!(matches!(approve(&engine), LinkPoll::Linked { .. }));
    assert_eq!(engine.first_sync().unwrap().len(), 2);

    let (start, clock) = (Instant::now(), chrono::Local::now());
    let tick = |step: u32| engine.tick(start + TICK * step, clock);
    (0..=12).for_each(tick);
    game.0.lock().unwrap().2 = "[766,1613]";
    (13..=24).for_each(tick);
    game.0.lock().unwrap().1 = Duration::from_secs(1000);
    (25..=36).for_each(tick);
    assert_eq!(engine.status().activity, Activity::Recording);
    engine.sync(chrono::Utc::now().timestamp()).unwrap();
    engine.save();

    // The browser still has the first account while Steam uses another one.
    let own = game.0.lock().unwrap().3.replace(1);
    assert!(engine.follow_steam());
    assert_eq!(engine.status().activity, Activity::OtherAccount);
    assert!(matches!(approve(&engine), LinkPoll::WrongAccount { .. }));
    assert_eq!(engine.status().activity, Activity::OtherAccount);
    game.0.lock().unwrap().3 = own;
    assert!(engine.follow_steam());
    engine.sync(chrono::Utc::now().timestamp()).unwrap();
    engine.close();

    let reopened = open();
    assert!(reopened.status().account_name.is_some());
    reopened.unlink().unwrap();
    assert_eq!(reopened.status().activity, Activity::NotLinked);
    assert_eq!(engine.sync(0).unwrap_err(), ApiError::NotLinked);
    assert_eq!(engine.status().activity, Activity::NotLinked);
    fs::remove_dir_all(folder).unwrap();
}
