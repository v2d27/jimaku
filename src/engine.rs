//! Sound in, subtitles out, on two threads: one listens and writes down what is said, the other one translates.
//!
//! The models are only in memory while listening.

use crate::config::{Quality, Source, Spoken, Updates};
use crate::cutter::{BLOCK, Cut, Cutter, RATE};
use crate::i18n::tr;
use crate::sentences;
use crate::slower::{SPEED, slower};
use crate::sound::{self, Sound};
use crate::system;
use crate::translate::Vietnamese;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tinyasr::{Files, Models, Transcription, Vad, VadState, Word};

/// Threads of the recognizer. One needs hardly less processor time, but shows a long sentence half a second later.
const THREADS: usize = 2;
/// Sound that is quieter than this is nothing at all: a paused video, a microphone that is off.
const NOTHING: f32 = 0.0002;
/// With more finished sentences than this waiting for the translator, the newest ones come first, to stay with the speaker.
/// The others follow when there is time, so that none is missing in the transcript.
const WAITING: usize = 3;
/// More than that never wait: some megabytes, or half an hour of speech.
const MOST: usize = 1000;
/// Speech without a word that is read a second time, in seconds.
const UNREAD: f32 = 1.0;
/// Seconds of sound that wait to be heard. With more, there is no time for text that is replaced soon.
const LATE: f32 = 1.5;
/// How often listening starts again by itself when the recording ends, for example because PipeWire was restarted.
const TRIES: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// The models are loaded.
    Listening,
    /// What sentence `id` says so far, and how many seconds ago it began.
    Original { id: u64, text: String, ago: f32 },
    /// `done`: it will not change any more.
    Vietnamese { id: u64, text: String, done: bool },
    /// Listening ended by itself.
    Failed(String),
}

type Send = Arc<dyn Fn(Update) + std::marker::Send + Sync>;

struct Sentence {
    id: u64,
    text: String,
    /// Somebody is still speaking, so better text follows soon.
    quick: bool,
    done: bool,
}

/// Sentences on the way to the translator.
#[derive(Default)]
struct Queue {
    waiting: Mutex<(VecDeque<Sentence>, bool)>,
    changed: Condvar,
}

impl Queue {
    fn put(&self, s: Sentence) {
        let mut q = self.waiting.lock().unwrap();
        // Only the newest state of a sentence counts, and a draft can wait until everything else is done.
        q.0.retain(|old| old.done);
        q.0.push_back(s);
        if q.0.len() > MOST {
            q.0.pop_front();
        }
        self.changed.notify_one();
    }

    fn close(&self) {
        self.waiting.lock().unwrap().1 = true;
        self.changed.notify_one();
    }

    /// None when listening is over.
    fn next(&self) -> Option<Sentence> {
        let mut q = self.changed.wait_while(self.waiting.lock().unwrap(), |q| q.0.is_empty() && !q.1).unwrap();
        if q.1 {
            None
        } else if q.0.len() > WAITING {
            // There is no time for the best words now.
            q.0.pop_back().map(|s| Sentence { quick: true, ..s })
        } else {
            q.0.pop_front()
        }
    }
}

/// Listens until it is dropped.
pub struct Engine {
    stop: Arc<AtomicBool>,
    queue: Arc<Queue>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.queue.close();
    }
}

impl Engine {
    pub fn start(home: &Path, spoken: Spoken, source: Source, quality: Quality, updates: Updates, send: impl Fn(Update) + std::marker::Send + Sync + 'static) -> Engine {
        let engine = Engine { stop: Arc::default(), queue: Arc::default() };
        let stop = engine.stop.clone();
        // For tests: what happens when, in seconds since the start of the sound.
        let log = std::env::var_os("JIMAKU_LOG").map(|_| std::sync::OnceLock::new());
        // Nothing arrives after the end, and the first problem is the one to show.
        let send: Send = Arc::new(move |u| {
            let failed = matches!(u, Update::Failed(_));
            if let Some(start) = &log {
                eprintln!("{:6.2} {u:?}", start.get_or_init(std::time::Instant::now).elapsed().as_secs_f32());
            }
            if !(if failed { stop.swap(true, Ordering::Relaxed) } else { stop.load(Ordering::Relaxed) }) {
                send(u);
            }
        });
        let (home, stop, queue) = (home.to_path_buf(), engine.stop.clone(), engine.queue.clone());
        named("listen", move || {
            let loaded = std::thread::scope(|s| {
                // The translation engine names its threads after this one.
                let load = || Vietnamese::load(&home, spoken, quality);
                let translator = std::thread::Builder::new().name("translate".into()).spawn_scoped(s, load).map_err(|e| e.to_string())?;
                Ok((Listener::load(&home, spoken)?, translator.join().map_err(|_| "translator".to_string())??))
            });
            let result = loaded.and_then(|(listener, translator)| {
                let translation = {
                    let (queue, send) = (queue.clone(), send.clone());
                    named("translate", move || translate(&translator, &queue, &send))
                };
                let mut next = 0;
                let mut tries = 0;
                let result = loop {
                    let started = Instant::now();
                    let result = sound::open(source, &stop).and_then(|sound| {
                        if tries == 0 {
                            send(Update::Listening);
                        }
                        listener.run(sound, &mut next, updates, quality, &stop, &queue, &send)
                    });
                    if started.elapsed() > Duration::from_secs(60) {
                        tries = 0;
                    }
                    tries += 1;
                    if result.is_ok() || stop.load(Ordering::Relaxed) || tries > TRIES {
                        break result;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                };
                if result.is_err() {
                    queue.close();
                }
                let _ = translation.join();
                result
            });
            if let Err(e) = result {
                send(Update::Failed(e));
            }
            system::give_memory_back();
        });
        engine
    }
}

/// The name is for tools that show threads.
fn named(name: &str, f: impl FnOnce() + std::marker::Send + 'static) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new().name(name.into()).spawn(f).expect("a thread can be started")
}

fn translate(translator: &Vietnamese, queue: &Queue, send: &Send) {
    // Most sentences end just as they were at the last pause.
    let mut last = (String::new(), String::new(), false);
    while let Some(Sentence { id, text, quick, done }) = queue.next() {
        if text != last.0 || (last.2 && !quick) {
            match translator.translate(&text, quick) {
                Ok(vietnamese) => last = (text, vietnamese, quick),
                Err(e) => return send(Update::Failed(e)),
            }
        }
        send(Update::Vietnamese { id, text: last.1.clone(), done });
    }
}

struct Listener {
    models: Models,
    /// Name of the language in the model.
    language: &'static str,
    detector: Vad,
}

impl Listener {
    fn load(home: &Path, spoken: Spoken) -> Result<Listener, String> {
        let read = |name: &str| {
            let path = home.join(name);
            std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let vad = read("speech/silero_vad.onnx")?;
        let (file, language) = crate::models::recognizer(spoken);
        let mut models = Models::load(Files { asr: &if spoken == Spoken::Japanese { with_letters(read(file)?) } else { read(file)? }, vad: &vad })?;
        models.set_threads(THREADS);
        Ok(Listener { models, language, detector: Vad::from_onnx(&vad)? })
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&self, mut sound: Box<dyn Sound>, id: &mut u64, updates: Updates, quality: Quality, stop: &AtomicBool, queue: &Queue, send: &Send) -> Result<(), String> {
        let every = updates.seconds().map(|s| (s * RATE as f32) as usize);
        let (mut cutter, mut state) = (Cutter::default(), VadState::new());
        let (mut bytes, mut block) = ([0u8; BLOCK * 2], [0f32; BLOCK]);
        // Words of the last reading, and what the person sees of the sentence that is not over.
        let (mut said, mut shown) = (vec![], String::new());
        while !stop.load(Ordering::Relaxed) {
            if sound.read_exact(&mut bytes).is_err() {
                return if stop.load(Ordering::Relaxed) { Ok(()) } else { Err(tr("The sound of the computer ended.")) };
            }
            for (to, from) in block.iter_mut().zip(bytes.as_chunks::<2>().0) {
                *to = f32::from(i16::from_le_bytes(*from)) / 32768.0;
            }
            let silent = block.iter().all(|s| s.abs() < NOTHING);
            let speech = if silent { 0.0 } else { self.detector.chunk(&mut state, &block) };
            let every = every.filter(|_| silent || sound.late() < LATE);
            let cut = cutter.push(&block, speech, every);
            if cut == Cut::Nothing {
                continue;
            }
            let known = cut == Cut::Done && cutter.is_fresh();
            let mut words = if known { std::mem::take(&mut said) } else { self.read(cutter.sound(), cutter.speech(), &said, cut != Cut::Draft) };
            let now = cutter.sound().len() as f32 / RATE as f32;
            // What is over gets a line for every sentence and is not read again: with several sentences at once, the
            // recognizer leaves some out.
            let over = match cut {
                Cut::Done => words.len(),
                Cut::Full => Some(sentences::settled(&words, now)).filter(|n| *n > 0).unwrap_or_else(|| sentences::best_cut(&words)),
                _ => sentences::settled(&words, now),
            };
            let mut finish = |(text, start): (String, f32)| {
                send(Update::Original { id: *id, text: text.clone(), ago: now - start });
                queue.put(Sentence { id: *id, text, quick: false, done: true });
                *id += 1;
            };
            let texts = sentences::sentences(&words[..over]).into_iter().map(|s| (sentences::text(&words[s.clone()]), words[s.start].start));
            let texts: Vec<_> = texts.filter(|(t, _)| !t.is_empty()).collect();
            // What the person has seen does not vanish, also when the last reading finds nothing.
            if texts.is_empty() && !shown.is_empty() && cut != Cut::Draft {
                finish((std::mem::take(&mut shown), 0.0));
            }
            if !texts.is_empty() {
                texts.into_iter().for_each(finish);
                shown.clear();
            }
            if cut == Cut::Done {
                cutter.clear();
                continue;
            }
            if over > 0 || cut == Cut::Full {
                let end = words.get(over.wrapping_sub(1)).map_or(now, |w| w.end);
                let start = words.get(over).map_or(now, |w| w.start);
                let gone = cutter.cut(sentences::between(cutter.sound(), end, start.max(end))) as f32 / RATE as f32;
                words.drain(..over);
                words.iter_mut().for_each(|w| (w.start, w.end) = ((w.start - gone).max(0.0), (w.end - gone).max(0.0)));
            }
            let text = sentences::text(&words);
            if !text.is_empty() {
                let ago = cutter.sound().len() as f32 / RATE as f32 - words[0].start;
                send(Update::Original { id: *id, text: text.clone(), ago });
                // The big model is too slow to translate the same sentence again and again.
                let quick = !cutter.is_pause();
                if quality == Quality::Light || !quick {
                    queue.put(Sentence { id: *id, text: text.clone(), quick, done: false });
                }
                shown = text;
            }
            said = words;
        }
        Ok(())
    }

    /// The words in a piece of sound. `speech`: for every block, whether somebody speaks. `before`: the words of
    /// the last reading. `last`: it is not read again.
    fn read(&self, sound: &[f32], speech: &[bool], before: &[Word], last: bool) -> Vec<Word> {
        let mut words = self.recognize(sound, 0.0);
        let mut from = 0.0;
        while let Some((start, end, place)) = sentences::hole(&words, speech, UNREAD, from) {
            // A longer sound sometimes makes the recognizer forget what it has heard already.
            let known = sentences::known(before, &words, (start, end, place));
            if let Some(w) = known.last() {
                from = w.end.max(start + 0.1);
                words.splice(place..place, known);
                continue;
            }
            let part = |seconds: f32| ((seconds * RATE as f32) as usize).min(sound.len());
            let hole = &sound[part(start)..part(end)];
            // The same sound would give the same words.
            let mut missing = if hole.len() < sound.len() { self.recognize(hole, start) } else { vec![] };
            if missing.is_empty() && (last || place < words.len()) {
                missing = self.recognize(&slower(hole), 0.0);
                missing.iter_mut().for_each(|w| (w.start, w.end) = (start + w.start * SPEED, start + w.end * SPEED));
            }
            // Then the rest of it, if there still is one.
            from = missing.last().map_or(end, |w| w.end.max(start + 0.1));
            words.splice(place..place, missing);
        }
        words
    }

    /// `at`: seconds before the sound, for the times of the words.
    fn recognize(&self, sound: &[f32], at: f32) -> Vec<Word> {
        // The recognizer writes the last word only when it has heard some silence after it.
        let mut sound = sound.to_vec();
        sound.resize(sound.len() + RATE / 2, 0.0);
        let Ok(mut all) = Transcription::new(&self.models, self.language, 2) else { return vec![] };
        all.push(&sound);
        all.finish();
        all.flatten().map(|w| Word { start: w.start + at, end: w.end + at, ..w }).collect()
    }
}

/// The model for Japanese gives a whole paragraph as one word, because Japanese has no spaces. The one for Chinese has a
/// setting that gives every character with its own time, which works here too. This adds it: after four letters, a list of
/// numbers and a list of texts, each with a count, and every name and text with its length. None: the file is different.
fn letters_added(file: &[u8]) -> Option<Vec<u8>> {
    let short = |at: usize| Some(u16::from_le_bytes(file.get(at..at + 2)?.try_into().ok()?) as usize);
    let count = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let mut at = 8;
    for _ in 0..count(4)? {
        at += 2 + short(at)? + 4;
    }
    let texts = count(at)?;
    let mut end = at + 4;
    for _ in 0..texts {
        let name = end + 2..end + 2 + short(end)?;
        if file.get(name.clone())? == b"lang.0.units" {
            return None;
        }
        end = name.end + 2 + short(name.end)?;
    }
    Some([&file[..at], &(texts + 1).to_le_bytes(), file.get(at + 4..end)?, b"\x0c\0lang.0.units\x04\0char", &file[end..]].concat())
}

fn with_letters(file: Vec<u8>) -> Vec<u8> {
    letters_added(&file).unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentence(id: u64, done: bool) -> Sentence {
        Sentence { id, text: String::new(), quick: false, done }
    }

    #[test]
    fn the_translator_gets_the_newest_state() {
        let q = Queue::default();
        q.put(sentence(1, false));
        q.put(sentence(1, true));
        q.put(sentence(2, false));
        q.put(sentence(2, false));
        let got: Vec<_> = (0..2).map(|_| q.next().unwrap()).map(|s| (s.id, s.done)).collect();
        assert_eq!(got, [(1, true), (2, false)]);
        q.close();
        assert!(q.next().is_none());
    }

    #[test]
    fn the_setting_for_letters_is_added_once() {
        let file = b"TZF7\x01\0\0\0\x01\0n\x05\0\0\0\x01\0\0\0\x06\0lang.0\x02\0jaREST";
        let new = letters_added(file).unwrap();
        assert_eq!(new, b"TZF7\x01\0\0\0\x01\0n\x05\0\0\0\x02\0\0\0\x06\0lang.0\x02\0ja\x0c\0lang.0.units\x04\0charREST");
        assert_eq!(letters_added(&new), None);
        assert_eq!(letters_added(b"TZF7\xff\0\0\0"), None);
    }

    #[test]
    fn a_slow_translator_begins_with_the_newest_and_forgets_none() {
        let q = Queue::default();
        (0..6).for_each(|id| q.put(sentence(id, true)));
        let got: Vec<_> = (0..6).map(|_| q.next().unwrap()).map(|s| (s.id, s.quick)).collect();
        assert_eq!(got, [(5, true), (4, true), (3, true), (0, false), (1, false), (2, false)]);
    }

    /// From sound to Vietnamese, to see on every kind of processor that both engines work: with `JIMAKU_WAV=tests/speech.wav`,
    /// and `XDG_DATA_HOME` for the models.
    #[test]
    #[ignore = "downloads 90 MB"]
    fn understands_a_sentence() {
        crate::models::download(Spoken::English, Quality::Light, &AtomicBool::new(false), |_| ()).unwrap();
        let (send, updates) = std::sync::mpsc::channel();
        let engine = Engine::start(&crate::models::home(), Spoken::English, Source::Computer, Quality::Light, Updates::Normal, move |u| drop(send.send(u)));
        let mut said = String::new();
        loop {
            match updates.recv_timeout(Duration::from_secs(60)).expect("a sentence within a minute") {
                Update::Original { text, .. } => said = text,
                Update::Vietnamese { text, done: true, .. } => {
                    println!("{said}\n{text}");
                    assert!(said.contains("Indian Ocean") && text.contains("Ấn Độ"));
                    break;
                }
                Update::Failed(e) => panic!("{e}"),
                _ => {}
            }
        }
        drop(engine);
    }

    /// Everything that a person gets to see from the sound file in `JIMAKU_WAV`, in real time: for `tools/session/lost.py`.
    #[test]
    #[ignore = "needs the models and a sound file"]
    fn hears() {
        let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        let (send, updates) = std::sync::mpsc::channel();
        let quality = if number("BEST") == 1 { Quality::Best } else { Quality::Light };
        let every = [Updates::Normal, Updates::Pauses, Updates::Fast][number("UPDATES")];
        let engine = Engine::start(&crate::models::home(), Spoken::ALL[number("SPOKEN")], Source::Computer, quality, every, move |u| drop(send.send(u)));
        let seconds = std::fs::metadata(std::env::var("JIMAKU_WAV").unwrap()).unwrap().len() / 32000 + 5;
        while updates.recv().unwrap() != Update::Listening {}
        let start = Instant::now();
        while let Some(left) = Duration::from_secs(seconds).checked_sub(start.elapsed()) {
            match updates.recv_timeout(left) {
                Ok(Update::Original { id, text, .. }) => println!("{:.1}\t{id}\toriginal\t{text}", start.elapsed().as_secs_f32()),
                Ok(Update::Vietnamese { id, text, done }) => println!("{:.1}\t{id}\t{}\t{text}", start.elapsed().as_secs_f32(), if done { "done" } else { "draft" }),
                Ok(other) => println!("{other:?}"),
                Err(_) => break,
            }
        }
        drop(engine);
    }
}
