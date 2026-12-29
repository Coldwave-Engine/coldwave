//! How a browser a test started is ended: asked to close, so that it goes by itself and
//! takes away what it made outside its profile folder (on a Mac a copy of the whole
//! application, which a killed Chrome leaves in the user's temporary folder for good).

use super::browser::*;

#[test]
fn a_browser_a_test_started_closes_when_asked_and_is_not_killed() {
    let test = "a_browser_a_test_started_closes_when_asked_and_is_not_killed";
    if !web_allowed(test) {
        return;
    }
    for asked in [&[][..], &["--remote-debugging-port=0"][..]] {
        let profile = scratch("web_closed").join("chrome");
        let mut browser = Browser::open_with("about:blank", profile.clone(), asked);
        // It writes its DevTools port into its profile as it starts; one that has not yet
        // cannot be asked.
        let until = Instant::now() + Duration::from_secs(30);
        while !profile.join("DevToolsActivePort").is_file() {
            assert!(Instant::now() < until, "Chrome never wrote its DevTools port into its profile");
            std::thread::sleep(Duration::from_millis(20));
        }
        // How long it takes says how busy the machine is, so it is not held. A Chrome whose
        // closing takes ten seconds ends itself with code 2: it was asked and went, as wanted.
        let Went { status, after } = browser.end().unwrap_or_else(|why| panic!("{why}"));
        let slow = after >= Duration::from_secs(10) && status.code() == Some(2);
        assert!(status.success() || slow, "Chrome ended by a signal or an error after {after:.1?}: {status}");
    }
}
