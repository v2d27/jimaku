//! The conversations with their sentences, and which of them are on the screen.

use crate::config::Spoken;
use crate::store::{self, Found};
use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Sentences in memory: more than a day of speech, some megabytes. The files have all of them.
const KEPT: usize = 20_000;

#[derive(Clone, Debug)]
pub struct Line {
    pub id: u64,
    pub original: String,
    pub vietnamese: String,
    /// The Vietnamese text belongs to the whole sentence.
    pub done: bool,
    pub start: Instant,
    pub changed: Instant,
}

/// Everything between a start and a stop.
#[derive(Clone, Debug)]
pub struct Talk {
    pub id: u64,
    /// `2026-12-31 08:41`
    pub started: String,
    pub spoken: Spoken,
    pub start: Instant,
    pub lines: VecDeque<Line>,
    /// Sentences that were left out at the beginning, because there are too many.
    pub dropped: usize,
    /// How many there are, also when they are only in the file.
    pub sentences: usize,
    /// From an earlier run of the program.
    pub earlier: bool,
    file: Option<PathBuf>,
    /// The sentences are only in the file.
    away: bool,
    /// Something could not be written, so it has to stay in memory.
    unsaved: bool,
}

#[derive(Default)]
pub struct Subtitles {
    /// The last one is the current one.
    pub talks: Vec<Talk>,
    /// Where conversations are kept. None: nowhere.
    pub folder: Option<PathBuf>,
    /// Of the current conversation.
    writer: Option<File>,
    /// What went wrong with the files, for the user.
    pub problem: Option<String>,
    next_talk: u64,
    /// Numbers of sentences are never used twice.
    pub next_line: u64,
}

impl Subtitles {
    pub fn kept_in(folder: PathBuf) -> Subtitles {
        Subtitles { folder: Some(folder), ..Default::default() }
    }

    /// The next sentences belong to a new conversation. Returns its number.
    pub fn begin(&mut self, started: String, spoken: Spoken, now: Instant) -> u64 {
        // One without a sentence is nothing to keep.
        self.talks.retain(|t| t.sentences > 0);
        self.writer = None;
        self.add(started, spoken, now);
        self.next_talk
    }

    fn add(&mut self, started: String, spoken: Spoken, start: Instant) -> &mut Talk {
        self.next_talk += 1;
        self.talks.push(Talk {
            id: self.next_talk,
            started,
            spoken,
            start,
            lines: VecDeque::new(),
            dropped: 0,
            sentences: 0,
            earlier: false,
            file: None,
            away: false,
            unsaved: false,
        });
        self.talks.last_mut().unwrap()
    }

    /// Conversations from earlier. A new one may have begun in the meantime.
    pub fn found(&mut self, all: Vec<Found>) {
        let new = std::mem::take(&mut self.talks);
        for f in all.into_iter().filter(|f| new.iter().all(|t| t.file.as_ref() != Some(&f.path))) {
            let t = self.add(f.started, f.spoken, Instant::now());
            (t.sentences, t.earlier, t.file, t.away) = (f.sentences, true, Some(f.path), true);
        }
        self.talks.extend(new);
    }

    /// Reads the sentences of a conversation, and lets go of all others except the current one.
    pub fn open(&mut self, id: u64) {
        let current = self.talks.last().map(|t| t.id);
        for t in &mut self.talks {
            if t.id != id && Some(t.id) != current && t.file.is_some() && !t.unsaved {
                t.lines = VecDeque::new();
                t.away = true;
            } else if t.id == id && t.away && let Some(path) = &t.file {
                match store::read(path, t.start, KEPT) {
                    Ok(lines) => (t.lines, t.away) = (lines.into(), false),
                    Err(e) => self.problem = Some(format!("{}: {e}", path.display())),
                }
            }
        }
    }

    /// Writes a sentence of the current conversation into its file.
    fn save(&mut self, i: usize) {
        let (Some(folder), Some(t)) = (&self.folder, self.talks.last_mut()) else { return };
        let Some(l) = t.lines.get(i) else { return };
        if self.writer.is_none() && !t.unsaved {
            match store::create(folder, &t.started, t.spoken) {
                Ok((path, file)) => (t.file, self.writer) = (Some(path), Some(file)),
                Err(e) => {
                    t.unsaved = true;
                    self.problem = Some(format!("{}: {e}", folder.display()));
                }
            }
        }
        // After a problem it goes on with the next sentence, for example when there is space again.
        let Some(Err(e)) = self.writer.as_mut().map(|w| store::write(w, t.dropped + i, l, t.start)) else { return };
        if !std::mem::replace(&mut t.unsaved, true) {
            self.problem = Some(format!("{}: {e}", folder.display()));
        }
    }

    /// `ago`: when the sentence began. Several can arrive together.
    pub fn original(&mut self, id: u64, text: String, now: Instant, ago: Duration) {
        self.next_line = self.next_line.max(id + 1);
        let Some(talk) = self.talks.last_mut() else { return };
        if let Some(l) = talk.lines.iter_mut().rfind(|l| l.id == id) {
            l.original = text;
            l.changed = now;
            return;
        }
        let start = now.checked_sub(ago).unwrap_or(now).max(talk.lines.back().map_or(talk.start, |l| l.start));
        talk.lines.push_back(Line { id, original: text, vietnamese: String::new(), done: false, start, changed: now });
        talk.sentences += 1;
        // The one before is over. Its translation may still be on the way, then it is written once more.
        if let Some(before) = talk.lines.len().checked_sub(2).filter(|i| !talk.lines[*i].done) {
            self.save(before);
        }
        if self.talks.iter().map(|t| t.lines.len()).sum::<usize>() > KEPT
            && let Some(oldest) = self.talks.iter_mut().find(|t| !t.lines.is_empty())
        {
            oldest.lines.pop_front();
            oldest.dropped += 1;
        }
    }

    pub fn vietnamese(&mut self, id: u64, text: String, done: bool, now: Instant) {
        let Some(t) = self.talks.last_mut() else { return };
        let Some(i) = t.lines.iter().rposition(|l| l.id == id) else { return };
        let l = &mut t.lines[i];
        (l.vietnamese, l.done, l.changed) = (text, done, now);
        if done {
            self.save(i);
        }
    }

    /// Nothing more comes for the last sentence.
    pub fn finish(&mut self) {
        let Some(t) = self.talks.last_mut() else { return };
        if let Some(l) = t.lines.back_mut().filter(|l| !l.done) {
            l.done = true;
            let last = t.lines.len() - 1;
            self.save(last);
        }
    }

    /// The newest sentences for the screen, oldest first. `hide`: how long they stay after their last change.
    pub fn visible(&self, count: usize, hide: Option<Duration>, now: Instant) -> Vec<&Line> {
        let mut out: Vec<&Line> = self.latest(count);
        // All go together: when the last one is still new, the one before it helps to understand it.
        if out.last().is_none_or(|l| hide.is_some_and(|h| now.duration_since(l.changed) >= h)) {
            out.clear();
        }
        // Not older than the pause that would have cleared the screen.
        if let (Some(h), Some(newest)) = (hide, out.last().map(|l| l.start)) {
            out.retain(|l| newest.saturating_duration_since(l.changed) < h);
        }
        out
    }

    /// Of the current conversation, oldest first.
    pub fn latest(&self, count: usize) -> Vec<&Line> {
        let lines = self.talks.last().map(|t| &t.lines);
        lines.map_or(vec![], |l| l.iter().skip(l.len().saturating_sub(count)).collect())
    }

    /// Time until the screen has to be cleared.
    pub fn until_hidden(&self, hide: Duration, now: Instant) -> Option<Duration> {
        (self.talks.last()?.lines.back()?.changed + hide).checked_duration_since(now)
    }

    pub fn talk(&self, id: u64) -> Option<&Talk> {
        self.talks.iter().find(|t| t.id == id)
    }

    /// Also deletes the file. The current one only gets empty while it goes on.
    pub fn remove(&mut self, id: u64, goes_on: bool) {
        let current = self.talks.last().is_some_and(|t| t.id == id);
        if current {
            self.writer = None;
        }
        let Some(t) = self.talks.iter_mut().find(|t| t.id == id) else { return };
        if let Some(path) = &t.file
            && let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            // It would be back after the next start.
            self.problem = Some(format!("{}: {e}", path.display()));
            return;
        }
        if goes_on && current {
            t.dropped += t.lines.len();
            t.lines.clear();
            (t.sentences, t.file, t.unsaved) = (0, None, false);
        } else {
            self.talks.retain(|t| t.id != id);
        }
    }
}

impl Talk {
    /// When a sentence was said, counted from the start.
    pub fn at(&self, l: &Line) -> String {
        clock(l.start.saturating_duration_since(self.start))
    }

    pub fn text(&self) -> String {
        self.lines.iter().map(|l| format!("{}\n{}\n", l.vietnamese, l.original)).collect::<Vec<_>>().join("\n")
    }

    /// As a subtitle file.
    pub fn srt(&self) -> String {
        let time = |t: Instant| {
            let ms = t.saturating_duration_since(self.start).as_millis();
            format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
        };
        let mut out = String::new();
        for (i, l) in self.lines.iter().enumerate() {
            // At least two seconds, but never into the next sentence.
            let end = l.changed.max(l.start + Duration::from_secs(2));
            let end = self.lines.get(i + 1).map_or(end, |next| end.min(next.start));
            out += &format!("{}\n{} --> {}\n{}\n{}\n\n", i + 1, time(l.start), time(end), l.vietnamese, l.original);
        }
        out
    }

    /// As a Markdown file: a heading, then for every sentence the time, the translation and what was said.
    pub fn markdown(&self, heading: &str) -> String {
        let mut out = format!("# {heading}\n\n{}\n", self.started);
        for l in &self.lines {
            out += &format!("\n**{}** {}\n> {}\n", self.at(l), plain(&l.vietnamese), plain(&l.original));
        }
        out
    }
}

/// Signs that mean something in Markdown stay what they are.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `1:02:03` or `2:03`
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> (Subtitles, Instant) {
        let t = Instant::now();
        let mut s = Subtitles::default();
        s.begin("2026-12-31 08:41".into(), Spoken::Japanese, t);
        for (id, at) in [(0, 1), (1, 4), (2, 30)] {
            s.original(id, format!("ja{id}"), t + Duration::from_secs(at), Duration::ZERO);
            s.vietnamese(id, format!("vi{id}"), true, t + Duration::from_secs(at + 1));
        }
        (s, t)
    }

    #[test]
    fn old_sentences_leave_the_screen() {
        let (mut s, t) = example();
        let hide = Some(Duration::from_secs(6));
        let ids = |s: &Subtitles, at: u64| s.visible(2, hide, t + Duration::from_secs(at)).iter().map(|l| l.id).collect::<Vec<_>>();
        // The one from long ago does not come back with a new one.
        assert_eq!(ids(&s, 32), [2]);
        assert_eq!(ids(&s, 37), [0u64; 0]);
        s.original(3, "ja3".into(), t + Duration::from_secs(34), Duration::ZERO);
        assert_eq!(ids(&s, 35), [2, 3]);
        assert_eq!(s.visible(9, None, t + Duration::from_secs(900)).len(), 4);
        assert_eq!(s.until_hidden(Duration::from_secs(6), t + Duration::from_secs(36)), Some(Duration::from_secs(4)));
    }

    #[test]
    fn a_draft_is_replaced() {
        let (mut s, t) = example();
        s.original(2, "longer".into(), t, Duration::ZERO);
        assert_eq!(s.latest(9).len(), 3);
        assert_eq!(s.latest(1)[0].original, "longer");
    }

    #[test]
    fn sentences_that_arrive_together_have_their_own_times() {
        let (mut s, t) = example();
        for (id, ago) in [(3, 5), (4, 2)] {
            s.original(id, "x".into(), t + Duration::from_secs(40), Duration::from_secs(ago));
        }
        assert!(s.talks[0].srt().contains("\n4\n00:00:35,000 --> 00:00:38,000\n"), "{}", s.talks[0].srt());
        assert_eq!(s.talks[0].at(&s.talks[0].lines[4]), "0:38");
    }

    #[test]
    fn every_start_is_a_conversation_of_its_own() {
        let (mut s, t) = example();
        let first = s.talks[0].id;
        s.begin("empty".into(), Spoken::Japanese, t);
        let second = s.begin("2026-12-31 09:00".into(), Spoken::Japanese, t);
        assert_eq!(s.talks.len(), 2, "one without a sentence is not kept");
        assert!(s.visible(3, None, t).is_empty(), "the screen starts empty too");
        s.original(s.next_line, "new".into(), t, Duration::ZERO);
        assert_eq!((s.talk(first).unwrap().lines.len(), s.talk(second).unwrap().lines.len()), (3, 1));
        assert_eq!(s.latest(9)[0].id, 3, "numbers are not used twice");
        s.remove(second, true);
        assert!(s.talk(second).unwrap().lines.is_empty(), "it goes on");
        s.remove(first, true);
        assert!(s.talk(first).is_none());
    }

    #[test]
    fn conversations_are_there_after_a_restart() {
        let dir = crate::store::tests::Folder::new("restart");
        let (mut s, t) = (Subtitles::kept_in(dir.0.clone()), Instant::now());
        s.begin("2026-12-31 08:41".into(), Spoken::Japanese, t);
        s.original(0, "ja0".into(), t + Duration::from_secs(1), Duration::ZERO);
        s.vietnamese(0, "vi0".into(), true, t + Duration::from_secs(2));
        s.original(1, "ja1".into(), t + Duration::from_secs(3), Duration::ZERO);
        s.original(2, "ja2".into(), t + Duration::from_secs(5), Duration::ZERO);
        // The program is killed here: the last one was still being said.
        let mut again = Subtitles::kept_in(dir.0.clone());
        again.found(store::list(&dir.0));
        assert_eq!((again.talks.len(), again.talks[0].sentences, again.talks[0].lines.len()), (1, 2, 0), "only read when it is opened");
        s.finish();

        let first = again.begin("2026-12-31 09:00".into(), Spoken::Korean, t);
        again.original(again.next_line, "ko".into(), t, Duration::ZERO);
        again.finish();
        let mut again = Subtitles::kept_in(dir.0.clone());
        let second = again.begin("2026-12-31 09:30".into(), Spoken::English, t);
        again.original(again.next_line, "en".into(), t, Duration::ZERO);
        again.finish();
        again.found(store::list(&dir.0));
        assert_eq!(again.talks.iter().map(|t| (t.started.as_str(), t.sentences)).collect::<Vec<_>>(), [("2026-12-31 08:41", 3), ("2026-12-31 09:00", 1), ("2026-12-31 09:30", 1)], "{first} {second}");

        let id = again.talks[0].id;
        again.open(id);
        assert_eq!(again.talk(id).unwrap().text(), "vi0\nja0\n\n\nja1\n\n\nja2\n");
        assert_eq!(again.talk(id).unwrap().at(&again.talk(id).unwrap().lines[2]), "0:05");
        let other = again.talks[1].id;
        again.open(other);
        assert_eq!((again.talk(id).unwrap().lines.len(), again.talk(other).unwrap().lines.len()), (0, 1), "one at a time");
        assert_eq!(again.talk(second).unwrap().lines.len(), 1, "and the current one");
        again.remove(id, false);
        assert_eq!(store::list(&dir.0).len(), 2);
        // The current one goes on after it was deleted, in a new file.
        again.remove(second, true);
        assert_eq!((store::list(&dir.0).len(), again.talks.len()), (1, 2));
        again.original(again.next_line, "more".into(), t, Duration::ZERO);
        again.finish();
        assert_eq!(store::list(&dir.0).last().unwrap().sentences, 1);
        assert_eq!(again.problem, None);
    }

    #[test]
    fn a_full_disk_loses_nothing() {
        let file = std::env::temp_dir().join(format!("jimaku-no-folder-{}", std::process::id()));
        std::fs::write(&file, "").unwrap();
        let (mut s, t) = (Subtitles::kept_in(file.clone()), Instant::now());
        let id = s.begin("2026-12-31 08:41".into(), Spoken::Japanese, t);
        s.original(0, "ja0".into(), t, Duration::ZERO);
        s.finish();
        assert!(s.problem.take().is_some());
        let next = s.begin("2026-12-31 09:00".into(), Spoken::Japanese, t);
        s.open(next);
        assert_eq!(s.talk(id).unwrap().lines.len(), 1, "it stays in memory");
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_very_long_time_does_not_fill_the_memory() {
        let (mut s, t) = example();
        s.begin("long".into(), Spoken::Japanese, t);
        (3..KEPT as u64 + 10).for_each(|id| s.original(id, String::new(), t, Duration::ZERO));
        assert_eq!(s.talks.iter().map(|t| t.lines.len()).sum::<usize>(), KEPT);
        assert_eq!((s.talks[0].dropped, s.talks[1].dropped), (3, 7), "the oldest go first");
    }

    #[test]
    fn files() {
        let (mut s, t) = example();
        s.vietnamese(2, "5 * 3 [x]".into(), true, t);
        let talk = &s.talks[0];
        assert!(talk.srt().starts_with("1\n00:00:01,000 --> 00:00:03,000\nvi0\nja0\n\n2\n00:00:04,000 --> "));
        let md = talk.markdown("Transcript");
        assert!(md.starts_with("# Transcript\n\n2026-12-31 08:41\n\n**0:01** vi0\n> ja0\n\n**0:04** vi1\n"), "{md}");
        assert!(md.ends_with("**0:30** 5 \\* 3 \\[x\\]\n> ja2\n"), "{md}");
        assert_eq!(clock(Duration::from_secs(3723)), "1:02:03");
        assert_eq!(clock(Duration::from_secs(65)), "1:05");
    }
}
