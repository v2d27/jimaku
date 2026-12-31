//! Turns the words that the recognizer has heard into sentences: which are over, and where one can be cut.

use crate::cutter::{BLOCK, RATE};
use std::ops::Range;
use tinyasr::Word;

/// So long after its end, the words of a sentence do not change any more, in seconds.
const SETTLED: f32 = 1.0;
/// Letters of a sentence that is worth a line of its own. "Yes." goes together with the next one.
const SHORT: usize = 6;

/// The text belongs together and ends here. Every sign has to be the last one of a word.
pub fn is_end(text: &str) -> bool {
    let text = text.trim_end_matches(['」', '』', '”', '’', '"', '）', ')']);
    match text.chars().next_back() {
        Some('。' | '！' | '？') => true,
        Some('.' | '!' | '?') => !is_short(text),
        _ => false,
    }
}

/// The point belongs to a word like "Mr." and not to the end of a sentence.
fn is_short(sentence: &str) -> bool {
    let last = sentence.trim_end_matches('.').rsplit(' ').next().unwrap_or("");
    ["Mr", "Mrs", "Ms", "Dr", "St", "vs", "No"].contains(&last) || (last.len() == 1 && last != "I" && last.chars().all(|c| c.is_ascii_uppercase()))
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

pub fn text(words: &[Word]) -> String {
    let mut text = String::new();
    for w in words {
        if !w.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
    tidy(&text)
}

/// The recognizer sometimes writes a second full stop, and only a sign when it heard no words.
fn tidy(text: &str) -> String {
    let text = text.replace("。.", "。").replace("？.", "？").replace("！.", "！");
    if text.chars().any(char::is_alphanumeric) { text.trim().to_string() } else { String::new() }
}

/// Sentences, as places in `words`. The last one may not be over.
pub fn sentences(words: &[Word]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    let mut from = 0;
    for i in 0..words.len() {
        let so_far = text(&words[from..=i]);
        if is_end(&so_far) && letters(&so_far) >= SHORT {
            out.push(from..i + 1);
            from = i + 1;
        }
    }
    if from < words.len() {
        // A short one at the end stays with the one before it, unless there was a pause.
        match out.last_mut() {
            Some(last) if is_end(&text(&words[from..])) && words[from].start - words[from - 1].end < 0.5 => last.end = words.len(),
            _ => out.push(from..words.len()),
        }
    }
    out
}

/// How many of the words belong to sentences that are over, while somebody is still speaking until `now`.
/// The recognizer ends everything with a full stop, so the last sentence says nothing.
pub fn settled(words: &[Word], now: f32) -> usize {
    let all = sentences(words);
    let over = all.iter().rev().skip(1).find(|s| words[s.end - 1].end + SETTLED <= now);
    over.map_or(0, |s| s.end)
}

/// Where a very long sentence is best cut: after a comma, or at the longest gap, but not near its start or end.
pub fn best_cut(words: &[Word]) -> usize {
    let (Some(first), Some(last)) = (words.first(), words.last()) else { return 0 };
    let (from, to) = (first.start + (last.end - first.start) * 0.4, last.end - SETTLED);
    let worth = |i: usize| {
        let comma = words[i - 1].text.ends_with(['、', '，', ',']);
        // A later cut leaves less behind.
        words[i].start - words[i - 1].end + if comma { 1.0 } else { 0.0 } + words[i].start * 0.01
    };
    let places = (1..words.len()).filter(|i| (from..=to).contains(&words[*i].start));
    places.max_by(|a, b| worth(*a).total_cmp(&worth(*b))).unwrap_or(words.len())
}

/// The quietest place between two words, in samples: their times are not exact.
pub fn between(sound: &[f32], end: f32, start: f32) -> usize {
    const STEP: usize = RATE / 100;
    let middle = ((end + start) / 2.0 * RATE as f32) as usize;
    let reach = (((start - end) / 2.0).clamp(0.12, 0.5) * RATE as f32) as usize;
    let places = (middle.saturating_sub(reach) / STEP..(middle + reach).min(sound.len()) / STEP).map(|i| i * STEP);
    let loud = |at: &usize| sound[at.saturating_sub(STEP)..(at + STEP).min(sound.len())].iter().map(|s| s * s).sum::<f32>();
    places.min_by(|a, b| loud(a).total_cmp(&loud(b))).unwrap_or(middle.min(sound.len()))
}

/// Speech of at least `least` seconds without a word: when several sentences follow each other quickly, the recognizer
/// sometimes stops after the first one. `from`: where to look. Returns the start and end in seconds, and the place for the
/// missing words.
pub fn hole(words: &[Word], speech: &[bool], least: f32, from: f32) -> Option<(f32, f32, usize)> {
    let block = BLOCK as f32 / RATE as f32;
    (0..=words.len()).find_map(|i| {
        let start = if i == 0 { 0.0 } else { words[i - 1].end }.max(from);
        let end = words.get(i).map_or(speech.len() as f32 * block, |w| w.start);
        let blocks = (start / block) as usize..((end / block) as usize).min(speech.len());
        let spoken = speech.get(blocks).map_or(0, |b| b.iter().filter(|s| **s).count());
        (spoken as f32 * block >= least).then_some((start, end, i))
    })
}

/// The words that an earlier reading, `before`, had in a hole of the new one. The times differ a little between readings,
/// so words that are also right beside the hole are left out.
pub fn known(before: &[Word], words: &[Word], (start, end, place): (f32, f32, usize)) -> Vec<Word> {
    let known: Vec<Word> = before.iter().filter(|w| w.start >= start - 0.1 && w.end <= end + 0.1).cloned().collect();
    let same = |a: &[Word], b: &[Word]| a.iter().map(|w| &w.text).eq(b.iter().map(|w| &w.text));
    let (left, right) = words.split_at(place);
    let first = (1..=known.len().min(left.len())).rev().find(|n| same(&known[..*n], &left[left.len() - n..])).unwrap_or(0);
    let known = &known[first..];
    let last = (1..=known.len().min(right.len())).rev().find(|n| same(&known[known.len() - n..], &right[..*n])).unwrap_or(0);
    let known = &known[..known.len() - last];
    if letters(&text(known)) < SHORT { vec![] } else { known.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word takes a quarter of a second; "_" is as long, without a word.
    fn words(text: &str) -> Vec<Word> {
        let all = text.split(' ').enumerate().filter(|(_, w)| *w != "_");
        all.map(|(i, w)| Word { text: w.into(), start: i as f32 / 4.0, end: (i + 1) as f32 / 4.0, join: !w.is_ascii() && !w.contains(|c: char| ('가'..='힣').contains(&c)) }).collect()
    }

    fn parts(input: &str) -> Vec<String> {
        let w = words(input);
        sentences(&w).into_iter().map(|r| text(&w[r])).collect()
    }

    #[test]
    fn every_sentence_is_one() {
        assert_eq!(parts("傘が 風で 舞い 続けた。 看板も 倒れて しまった！ 本当に そう ですか？"), ["傘が風で舞い続けた。", "看板も倒れてしまった！", "本当にそうですか？"]);
        assert_eq!(parts("Mr. Sato paid 3.5 yen. He was happy."), ["Mr. Sato paid 3.5 yen.", "He was happy."]);
        assert_eq!(parts("비가 많이 옵니다. 우산이 있어요?"), ["비가 많이 옵니다.", "우산이 있어요?"]);
        assert_eq!(parts("今 天 下 雨 了 吗？ 你 有 没 有 带 伞？"), ["今天下雨了吗？", "你有没有带伞？"]);
    }

    #[test]
    fn short_answers_stay_with_their_neighbour() {
        assert_eq!(parts("はい。 そう 思って います。 ええ。"), ["はい。そう思っています。ええ。"]);
        assert_eq!(parts("そう 思って います。 _ _ _ ええ。"), ["そう思っています。", "ええ。"]);
    }

    #[test]
    fn a_sentence_is_over_when_others_follow() {
        let w = words("傘が 風で 舞い 続けた。 看板も 倒れて しまった。");
        // The end of the last one only means that the sound ends there.
        assert_eq!(settled(&w, 1.8), 0);
        assert_eq!(settled(&w, 2.0), 4);
        assert_eq!(settled(&w[..4], 9.0), 0);
    }

    #[test]
    fn a_long_one_is_cut_at_a_comma() {
        let w = words("a b c, d e f g h i, j k l m n o p q r");
        assert_eq!(text(&w[..best_cut(&w)]), "a b c, d e f g h i,");
        let w = words("a b c d e f g h i j k _ l m n o p q r");
        assert_eq!(best_cut(&w), 11);
        assert_eq!(best_cut(&words("a b")), 2);
    }

    #[test]
    fn unread_speech_is_found() {
        let w = words("a b c d");
        let blocks = |seconds: f32| (seconds * RATE as f32) as usize / BLOCK;
        let mut speech = vec![true; blocks(3.0)];
        assert_eq!(hole(&w, &speech, 1.0, 0.0).map(|h| (h.0, h.2)), Some((1.0, 4)));
        assert_eq!(hole(&w, &speech, 1.0, 2.5), None);
        speech[blocks(1.2)..].fill(false);
        assert_eq!(hole(&w, &speech, 1.0, 0.0), None);
        assert_eq!(hole(&words("a _ _ _ _ _ b"), &vec![true; blocks(1.75)], 1.0, 0.0).map(|h| h.2), Some(1));
    }

    #[test]
    fn words_of_an_earlier_reading_stay() {
        let before = words("one two. three hundred cars. four five.");
        let kept = |new: &str, hole| text(&known(&before, &words(new), hole));
        assert_eq!(kept("one two. _ _ _ four five.", (0.5, 1.25, 2)), "three hundred cars.");
        assert_eq!(kept("_ _ _ _ _ four five.", (0.0, 1.25, 0)), "one two. three hundred cars.");
        // The same words, only a little earlier or later.
        assert_eq!(kept("one two. three hundred cars.", (0.5, 1.25, 5)), "");
        assert_eq!(kept("one two. four five.", (0.5, 1.75, 2)), "three hundred cars.");
    }

    #[test]
    fn the_cut_is_in_the_quiet_place() {
        let mut sound = vec![0.3; RATE];
        sound[8800..9200].fill(0.0);
        assert!((8800..=9200).contains(&between(&sound, 0.5, 0.52)));
    }

    #[test]
    fn signs_without_words_are_nothing() {
        assert_eq!(tidy("風で舞い。. 看板も。."), "風で舞い。 看板も。");
        assert_eq!(tidy("。."), "");
    }
}
