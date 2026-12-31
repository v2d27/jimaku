//! Looks once a day whether GitHub has a newer release, and installs it when the user asks for it.

use crate::system::{self, program};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const RELEASES: &str = "https://github.com/v2d27/jimaku/releases";
const DAY: u64 = 24 * 60 * 60;
/// After a look without an answer, for example without a connection right after the login.
const RETRY: Duration = Duration::from_secs(60 * 60);

/// `YYYYMMdd-HHmm`. Such a text is also safe as a part of an address or a command.
fn is_release(text: &str) -> bool {
    let digits = |t: &str, n| t.len() == n && t.bytes().all(|b| b.is_ascii_digit());
    text.split_once('-').is_some_and(|(day, time)| digits(day, 8) && digits(time, 4))
}

/// False for a copy that was built from the source code without a release number.
pub fn is_a_release(version: &str) -> bool {
    release_of(version).is_some()
}

/// The release a version is based on: `20261229-1100-3-gabc` was built 3 commits after `20261229-1100`.
fn release_of(version: &str) -> Option<&str> {
    version.get(..13).filter(|t| is_release(t) && matches!(version.as_bytes().get(13), None | Some(b'-')))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What the last look has found. Kept in a file, so that a restart does not ask again.
#[derive(Default, Debug)]
pub struct Updates {
    checked: u64,
    latest: Option<String>,
    tried: Option<Instant>,
}

impl Updates {
    fn path() -> PathBuf {
        system::folder("XDG_STATE_HOME", system::state).join("update")
    }

    fn parse(text: &str) -> Self {
        let mut words = text.split_whitespace();
        Self {
            checked: words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
            latest: words.next().filter(|w| is_release(w)).map(Into::into),
            tried: None,
        }
    }

    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(Self::path()).unwrap_or_default())
    }

    fn save(&self, path: &Path) -> std::io::Result<()> {
        path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        std::fs::write(path, format!("{} {}\n", self.checked, self.latest.as_deref().unwrap_or("")))
    }

    fn is_due(&self, now: u64) -> bool {
        // The difference in both directions: a clock that was wrong must not stop the check for years.
        now.abs_diff(self.checked) >= DAY && self.tried.is_none_or(|t| t.elapsed() >= RETRY)
    }

    /// True when it is time to look again.
    pub fn due(&self) -> bool {
        self.is_due(now())
    }

    /// The caller looks now.
    pub fn start(&mut self) {
        self.tried = Some(Instant::now());
    }

    /// Hours since the last answer, and the newest release at that time.
    pub fn last(&self) -> Option<(u64, &str)> {
        self.latest.as_deref().filter(|_| self.checked > 0).map(|l| (now().saturating_sub(self.checked) / 3600, l))
    }

    pub fn found(&mut self, latest: String) {
        self.checked = now();
        self.latest = Some(latest);
        if let Err(e) = self.save(&Self::path()) {
            eprintln!("jimaku: time of the update check not saved: {e}");
        }
    }

    /// The release to offer. Nothing for a program that was built without a release number.
    pub fn newer_than(&self, version: &str) -> Option<&str> {
        // Year first and always the same length: the order of the text is the order in time.
        self.latest.as_deref().filter(|l| release_of(version).is_some_and(|v| *l > v))
    }
}

/// What a program writes, or its last words after a failure.
fn run(name: &str, args: &[&str], variables: &[(&str, &str)]) -> Result<String, String> {
    let out = program(name).args(args).envs(variables.iter().copied()).stdin(Stdio::null()).output().map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let problem = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if problem.is_empty() { format!("{name}: {}", out.status) } else { problem })
}

/// Asks GitHub for the newest release. The page of the newest release forwards to its number;
/// nothing about this computer is sent.
pub fn latest() -> Result<String, String> {
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let page = format!("{RELEASES}/latest");
    let target = run("curl", &["-fsS", "--proto", "=https", "--max-time", "20", "-o", nowhere, "-w", "%{redirect_url}", &page], &[])?;
    release_in(&target).map(Into::into)
}

/// For a short time after a release GitHub may still forward to the list without a number. That is
/// not an answer: it must not count as the look of this day.
fn release_in(address: &str) -> Result<&str, String> {
    let last = address.trim().rsplit('/').next().unwrap_or("");
    if is_release(last) { Ok(last) } else { Err(format!("no release number in \"{}\"", address.trim())) }
}

/// Runs the installer of a release, the same one as for the first time. This program goes on until it is started again.
/// Returns where the new one is.
pub fn install(release: &str) -> Result<PathBuf, String> {
    if !is_release(release) {
        return Err(format!("\"{release}\" is not a release"));
    }
    let files = format!("{RELEASES}/download/{release}");
    let variables = [("JIMAKU_RELEASES", files.as_str()), ("JIMAKU_UPGRADE", "1")];
    let out = if cfg!(windows) {
        let script = "$ErrorActionPreference = 'Stop'; Invoke-RestMethod \"$env:JIMAKU_RELEASES/install.ps1\" | Invoke-Expression";
        run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script], &variables)
    } else {
        let script = "set -o pipefail; curl -fsSL --proto =https --retry 3 \"$JIMAKU_RELEASES/install.sh\" | bash";
        run("bash", &["-c", script], &variables)
    }?;
    installed(&out).ok_or_else(|| format!("the installer did not say where the program is: {out}"))
}

/// The last line of the installer.
fn installed(out: &str) -> Option<PathBuf> {
    Some(PathBuf::from(out.lines().last()?.trim())).filter(|p| p.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_release_numbers() {
        assert!(is_release("20261229-1100"));
        for bad in ["", "releases", "v1.2.3", "20261229", "20261229-11", "20261229-110a", "2026122９-1100", "20261229-1100;id", "20261229-1100-1"] {
            assert!(!is_release(bad), "{bad}");
        }
        assert_eq!(release_of("20261229-1100"), Some("20261229-1100"));
        assert_eq!(release_of("20261229-1100-3-gabc1234-dirty"), Some("20261229-1100"));
        assert_eq!(release_of("20261229-11005"), None);
        assert_eq!(release_of("development"), None);
        assert_eq!(release_of("2329fec"), None);
        assert!(install("20261229-1100;id").is_err());
    }

    #[test]
    fn reads_the_answers() {
        assert_eq!(release_in("https://github.com/v2d27/jimaku/releases/tag/20261229-1125\n"), Ok("20261229-1125"));
        assert!(release_in("https://github.com/v2d27/jimaku/releases").is_err());
        assert!(release_in("").is_err());
        assert_eq!(installed("Downloading\n") , None);
        #[cfg(unix)]
        assert_eq!(installed("Downloading\n/home/a b/.local/bin/jimaku\n"), Some("/home/a b/.local/bin/jimaku".into()));
    }

    #[test]
    fn offers_only_newer_releases() {
        let u = Updates::parse("1 20261229-1100");
        assert_eq!(u.newer_than("20261228-2359"), Some("20261229-1100"));
        assert_eq!(u.newer_than("20261229-1059-2-gabc1234"), Some("20261229-1100"));
        assert_eq!(u.newer_than("20261229-1100"), None);
        assert_eq!(u.newer_than("20270101-0000"), None);
        assert_eq!(u.newer_than("development"), None);
        assert_eq!(Updates::parse("1").newer_than("20200101-0000"), None);
        assert_eq!(Updates::parse("1 $(id)").newer_than("20200101-0000"), None);
    }

    #[test]
    fn looks_once_a_day() {
        let mut u = Updates::parse("1000000 20261229-1100");
        assert!(!u.is_due(1_000_000 + DAY - 1));
        assert!(u.is_due(1_000_000 + DAY));
        assert!(u.is_due(1_000_000 - DAY), "the clock was wrong");
        assert!(Updates::parse("").is_due(now()), "never looked");
        u.start();
        assert!(!u.is_due(1_000_000 + DAY), "a failed look is not repeated right away");
    }

    #[test]
    fn remembers_the_result() {
        let dir = crate::store::tests::Folder::new("update");
        let path = dir.0.join("update");
        Updates { checked: 5, latest: Some("20261229-1100".into()), tried: None }.save(&path).unwrap();
        let u = Updates::parse(&std::fs::read_to_string(&path).unwrap());
        assert_eq!((u.checked, u.latest.as_deref()), (5, Some("20261229-1100")));
    }
}
