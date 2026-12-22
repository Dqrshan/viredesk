use std::{sync::mpsc, time::Duration};

use semver::Version;
use serde::Deserialize;

const RELEASES: &str = "https://github.com/Dqrshan/viredesk/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub fn check(ctx: eframe::egui::Context) -> mpsc::Receiver<Version> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Option<Version> {
            let current = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
            let response = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(8))
                .user_agent(concat!("VireDesk/", env!("CARGO_PKG_VERSION")))
                .build()
                .ok()?
                .get("https://api.github.com/repos/Dqrshan/viredesk/releases/latest")
                .send()
                .ok()?
                .error_for_status()
                .ok()?;
            let release: Release = response.json().ok()?;
            newer_version(&current, &release.tag_name)
        })();
        if let Some(version) = result {
            let _ = sender.send(version);
            ctx.request_repaint();
        }
    });
    receiver
}

pub fn releases_url() -> &'static str {
    RELEASES
}

fn newer_version(current: &Version, tag: &str) -> Option<Version> {
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    (latest > *current && latest.pre.is_empty()).then_some(latest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_only_newer_stable_semantic_versions() {
        let current = Version::parse("0.1.0").unwrap();
        assert_eq!(
            newer_version(&current, "v0.2.0"),
            Some(Version::parse("0.2.0").unwrap())
        );
        assert!(newer_version(&current, "v0.1.0").is_none());
        assert!(newer_version(&current, "v0.2.0-beta.1").is_none());
        assert!(newer_version(&current, "broken").is_none());
    }
}
