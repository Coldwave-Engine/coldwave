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
        assert!(browser.end(), "Chrome did not close when asked and was killed");
        let status = browser.child.wait().unwrap();
        assert_eq!(status.code(), Some(0), "Chrome ended by a signal or an error: {status}");
    }
}
