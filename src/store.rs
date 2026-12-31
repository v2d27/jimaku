//! Conversations on the disk: a text file for each one, so that they are still there after a restart.
//!
//! The first line says what it is, then every sentence has a line. Lines are only added, so a crash or a full disk cannot
//! damage what is there already. When a sentence is written again, the last one counts.

use crate::config::Spoken;
use crate::subtitle::Line;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HEAD: &str = "jimaku 1";

/// What the list needs to know about a conversation.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub started: String,
    pub spoken: Spoken,
    pub sentences: usize,
}

/// A new file. The names are in the order of time.
pub fn create(folder: &Path, started: &str, spoken: Spoken) -> io::Result<(PathBuf, File)> {
    // Nobody else on this computer may read what was said.
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700).create(folder)?;
    #[cfg(not(unix))]
    std::fs::create_dir_all(folder)?;
    for i in 1..1000 {
        let path = folder.join(format!("{} {i:03}.txt", started.replace(':', ".")));
        match OpenOptions::new().append(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(format!("{HEAD}\t{started}\t{}\n", word(spoken)).as_bytes())?;
                return Ok((path, f));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// `number`: the place of the sentence in its conversation. `start`: when the conversation began.
pub fn write(file: &mut File, number: usize, l: &Line, start: Instant) -> io::Result<()> {
    let ms = |t: Instant| t.saturating_duration_since(start).as_millis();
    // In one piece, so that there is never half a line of two sentences.
    file.write_all(format!("{number}\t{}\t{}\t{}\t{}\n", ms(l.start), ms(l.changed), packed(&l.vietnamese), packed(&l.original)).as_bytes())
}

/// All conversations, oldest first. Files that are something else are left alone.
pub fn list(folder: &Path) -> Vec<Found> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "txt"));
    paths.sort();
    paths.into_iter().filter_map(look).filter(|f| f.sentences > 0).collect()
}

fn look(path: PathBuf) -> Option<Found> {
    let mut file = BufReader::new(File::open(&path).ok()?);
    let mut line = vec![];
    file.read_until(b'\n', &mut line).ok()?;
    let (started, spoken) = head(std::str::from_utf8(&line).ok()?)?;
    // Some sentences are there twice, so the lines alone do not tell how many there are.
    let (mut first, mut last) = (usize::MAX, 0);
    loop {
        line.clear();
        if file.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        let digits = line.iter().take_while(|b| b.is_ascii_digit()).count();
        if let Some(n) = std::str::from_utf8(&line[..digits]).ok().and_then(|n| n.parse().ok()) {
            (first, last) = (first.min(n), last.max(n));
        }
    }
    Some(Found { path, started, spoken, sentences: if first > last { 0 } else { last - first + 1 } })
}

/// The last `most` sentences of a conversation that began at `start`.
pub fn read(path: &Path, start: Instant, most: usize) -> io::Result<Vec<Line>> {
    let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
    let mut lines = BTreeMap::new();
    for l in text.lines().skip(1) {
        // The last line can be cut off when the computer lost its power.
        let mut parts = l.split('\t');
        let mut number = || parts.next().and_then(|p| p.parse::<u64>().ok());
        let (Some(id), Some(from), Some(to)) = (number(), number(), number()) else { continue };
        let (Some(vietnamese), Some(original)) = (parts.next(), parts.next()) else { continue };
        let at = |ms: u64| start.checked_add(Duration::from_millis(ms)).unwrap_or(start);
        lines.insert(id, Line { id, original: unpacked(original), vietnamese: unpacked(vietnamese), done: true, start: at(from), changed: at(to) });
    }
    let too_many = lines.len().saturating_sub(most);
    Ok(lines.into_values().skip(too_many).collect())
}

fn head(line: &str) -> Option<(String, Spoken)> {
    let mut parts = line.trim_end().split('\t');
    let (kind, started, spoken) = (parts.next()?, parts.next()?, parts.next()?);
    let spoken = Spoken::ALL.into_iter().find(|s| word(*s) == spoken)?;
    (kind == HEAD).then(|| (started.to_string(), spoken))
}

fn word(spoken: Spoken) -> &'static str {
    match spoken {
        Spoken::Japanese => "japanese",
        Spoken::English => "english",
        Spoken::Korean => "korean",
        Spoken::Chinese => "chinese",
    }
}

/// Without line ends and tabs, which separate sentences and their parts.
fn packed(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn unpacked(text: &str) -> String {
    let (mut out, mut chars) = (String::with_capacity(text.len()), text.chars());
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(c) => c,
                None => '\\',
            },
            c => c,
        });
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An empty folder that goes away again.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("jimaku-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn line(vietnamese: &str, start: Instant, at: u64) -> Line {
        let start = start + Duration::from_secs(at);
        Line { id: 0, original: "日本語".into(), vietnamese: vietnamese.into(), done: true, start, changed: start + Duration::from_secs(1) }
    }

    #[test]
    fn a_conversation_comes_back() {
        let (dir, t) = (Folder::new("store"), Instant::now());
        let (path, mut f) = create(&dir.0, "2026-12-31 08:41", Spoken::Korean).unwrap();
        // The second one gets its translation after the third one.
        for (number, text, at) in [(0, "một", 1), (1, "", 4), (2, "a\tb\\n\nc", 9), (1, "hai", 4)] {
            write(&mut f, number, &line(text, t, at), t).unwrap();
        }
        f.write_all("3\t12".as_bytes()).unwrap(); // the power went off
        let lines = read(&path, t, 99).unwrap();
        assert_eq!(lines.iter().map(|l| l.vietnamese.as_str()).collect::<Vec<_>>(), ["một", "hai", "a\tb\\n\nc"]);
        assert_eq!((lines[1].start, lines[1].changed, lines[1].original.as_str()), (t + Duration::from_secs(4), t + Duration::from_secs(5), "日本語"));
        assert_eq!(read(&path, t, 1).unwrap().len(), 1);

        let (other, mut f) = create(&dir.0, "2026-12-31 08:41", Spoken::English).unwrap();
        assert_eq!(list(&dir.0).len(), 1, "one without a sentence is not shown");
        write(&mut f, 7, &line("x", t, 1), t).unwrap();
        std::fs::write(dir.0.join("notes.txt"), "something else").unwrap();
        let found = list(&dir.0);
        assert_eq!(found.iter().map(|f| (&f.path, f.spoken, f.sentences)).collect::<Vec<_>>(), [(&path, Spoken::Korean, 4), (&other, Spoken::English, 1)]);
        assert_eq!(found[0].started, "2026-12-31 08:41");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_them() {
        let dir = Folder::new("private");
        create(&dir.0, "2026-12-31 08:41", Spoken::Korean).unwrap();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&dir.0).unwrap().permissions()) & 0o777, 0o700);
    }
}
