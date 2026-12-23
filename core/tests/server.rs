//! Goes through the whole life of the app against a local bongodex server and a pretend game.
//! Needs BONGODEX_TEST_ORIGIN and BONGODEX_TEST_COOKIE, the session cookie of an invited account:
//! `cargo test -p bongodex-core --test server -- --ignored`

use bongodex_core::{
    api::{ApiError, LinkPoll},
    engine::{Activity, Engine, TICK},
    game::RawValue,
    platform::Platform,
};
use std::{
    env, fs,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Pretend(Arc<Mutex<(bool, Duration, &'static str)>>);

impl Platform for Pretend {
    fn game_running(&self) -> bool {
        self.0.lock().unwrap().0
    }
    fn idle_for(&self) -> Duration {
        self.0.lock().unwrap().1
    }
    fn game_settings(&self) -> Option<Vec<(String, RawValue)>> {
        let equipped = self.0.lock().unwrap().2;
        Some(vec![
            ("EQUIPPED_ITEMS_3_h1".into(), RawValue::Text(equipped.into())),
            ("Favorite_599_h2".into(), RawValue::Number(1)),
        ])
    }
}

#[test]
#[ignore = "needs a local bongodex server"]
fn links_records_sends_and_disconnects() {
    let origin = env::var("BONGODEX_TEST_ORIGIN").unwrap();
    let folder = env::temp_dir().join(format!("bongodex-server-test-{}", std::process::id()));
    let game = Pretend(Arc::new(Mutex::new((true, Duration::ZERO, "[599,766]"))));
    let open = || Engine::new(&origin, Box::new(game.clone()), folder.join("state.json"));
    let engine = open();

    engine.register().unwrap();
    let link = engine.start_link().unwrap();
    assert!(matches!(engine.poll_link(&link.device_code), Ok(LinkPoll::Pending)));
    let approved = ureq::post(format!("{origin}/api/desktop/link/approve"))
        .header("Cookie", env::var("BONGODEX_TEST_COOKIE").unwrap())
        .header("Origin", &origin)
        .send_json(serde_json::json!({ "code": link.user_code }))
        .unwrap();
    assert_eq!(approved.status(), 200);
    assert!(matches!(engine.poll_link(&link.device_code), Ok(LinkPoll::Linked { .. })));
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

    let reopened = open();
    assert!(reopened.status().account_name.is_some());
    reopened.unlink(env::var("BONGODEX_TEST_KEEP").is_err()).unwrap();
    assert_eq!(reopened.status().activity, Activity::NotLinked);
    assert_eq!(engine.sync(0).unwrap_err(), ApiError::NotLinked);
    assert_eq!(engine.status().activity, Activity::NotLinked);
    fs::remove_dir_all(folder).unwrap();
}
