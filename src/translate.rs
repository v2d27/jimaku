//! Japanese, English, Korean or Chinese text to Vietnamese text.
//!
//! **Light:** two small models, to English and from there to Vietnamese. Together they need a tenth of the memory of the
//! big one, and no small model goes the direct way well. **Best:** NLLB 1.3B from Meta.

use crate::config::{Quality, Spoken};
use crate::sentences::is_end;
use ct2rs::tokenizers::sentencepiece::Tokenizer as Pair;
use ct2rs::{ComputeType, Config, Tokenizer, TranslationOptions, Translator};
use sentencepiece::SentencePieceProcessor;
use std::path::Path;

/// One thread is quick enough for the small models and costs a third less processor time than two.
const fn threads(quality: Quality) -> usize {
    match quality {
        Quality::Light => 1,
        Quality::Best => 4,
    }
}

/// NLLB wants the languages as words in the sentence.
struct Nllb(SentencePieceProcessor, &'static str);

impl Tokenizer for Nllb {
    fn encode(&self, input: &str) -> anyhow::Result<Vec<String>> {
        let pieces = self.0.encode(input)?.into_iter().map(|p| p.piece);
        Ok(std::iter::once(self.1.into()).chain(pieces).chain(["</s>".into()]).collect())
    }

    fn decode(&self, tokens: Vec<String>) -> anyhow::Result<String> {
        let words: Vec<String> = tokens.into_iter().filter(|t| t != "vie_Latn" && t != "</s>").collect();
        Ok(self.0.decode_pieces(&words)?)
    }
}

enum Models {
    /// The first one is not needed for English.
    Light { english: Option<Translator<Pair>>, vietnamese: Translator<Pair> },
    Best(Translator<Nllb>),
}

pub struct Vietnamese {
    models: Models,
    spoken: Spoken,
}

fn options(sentences: &[String], quick: bool) -> TranslationOptions<String, String> {
    // Unclear speech can make a model repeat itself without an end.
    let longest = sentences.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    TranslationOptions {
        beam_size: if quick { 1 } else { 4 },
        max_decoding_length: (longest * 2 + 16).min(200),
        no_repeat_ngram_size: 4,
        ..Default::default()
    }
}

fn translate<T: Tokenizer + Sync>(model: &Translator<T>, sentences: &[String], quick: bool) -> Result<Vec<String>, String> {
    let out = model.translate_batch(sentences, &options(sentences, quick), None).map_err(|e| e.to_string())?;
    Ok(out.into_iter().map(|(text, _)| text.trim().to_string()).collect())
}

impl Vietnamese {
    pub fn load(home: &Path, spoken: Spoken, quality: Quality) -> Result<Vietnamese, String> {
        let config = Config { compute_type: ComputeType::INT8, num_threads_per_replica: threads(quality), ..Config::default() };
        let pair = |folder: &str| {
            let path = home.join("light").join(folder);
            let words = Pair::from_file(path.join("source.spm"), path.join("target.spm"))?;
            Translator::with_tokenizer(&path, words, &config)
        };
        let models = match quality {
            Quality::Light => {
                let english = match spoken {
                    Spoken::Japanese => Some("ja-en"),
                    Spoken::English => None,
                    Spoken::Korean => Some("ko-en"),
                    Spoken::Chinese => Some("zh-en"),
                };
                english.map(pair).transpose().and_then(|english| Ok(Models::Light { english, vietnamese: pair("en-vi")? }))
            }
            Quality::Best => {
                let path = home.join("best");
                let words = SentencePieceProcessor::open(path.join("sentencepiece.model")).map_err(|e| e.to_string())?;
                let name = match spoken {
                    Spoken::Japanese => "jpn_Jpan",
                    Spoken::English => "eng_Latn",
                    Spoken::Korean => "kor_Hang",
                    Spoken::Chinese => "zho_Hans",
                };
                Translator::with_tokenizer(&path, Nllb(words, name), &config).map(Models::Best)
            }
        };
        models.map(|models| Vietnamese { models, spoken }).map_err(|e| e.to_string())
    }

    /// `quick` takes half the time and is a little less correct: for text that is replaced soon.
    pub fn translate(&self, original: &str, quick: bool) -> Result<String, String> {
        // One sentence at a time: with several, the models leave some out.
        let sentences = split(original);
        if sentences.is_empty() {
            return Ok(String::new());
        }
        let out: Vec<String> = match &self.models {
            Models::Light { english, vietnamese } => {
                let english = match english {
                    Some(model) => translate(model, &sentences, quick)?.iter().flat_map(|s| split(s)).collect(),
                    None => sentences,
                };
                if english.is_empty() {
                    return Ok(String::new());
                }
                let right = currency(original, self.spoken);
                let out = translate(vietnamese, &english, quick)?;
                out.into_iter().map(|v| right.map_or_else(|| v.clone(), |money| keep_currency(&v, money))).collect()
            }
            Models::Best(model) => {
                let start = vec![vec!["vie_Latn".to_string()]; sentences.len()];
                let out = model.translate_batch_with_target_prefix(&sentences, &start, &options(&sentences, quick), None);
                out.map_err(|e| e.to_string())?.into_iter().map(|(text, _)| text.trim().to_string()).collect()
            }
        };
        Ok(out.join(" "))
    }
}

/// The money that is spoken about, when there is only one kind of it: the word in Vietnamese.
fn currency(original: &str, spoken: Spoken) -> Option<&'static str> {
    let has = |words: &[&str]| words.iter().any(|w| original.contains(w));
    let word = |words: &[&str]| original.split(|c: char| !c.is_alphanumeric()).any(|w| words.iter().any(|x| w.eq_ignore_ascii_case(x)));
    // "10 won" but not "he won".
    let after_number = |name: &str| {
        let words: Vec<&str> = original.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
        words.windows(2).any(|w| w[1].eq_ignore_ascii_case(name) && (w[0].ends_with(|c: char| c.is_ascii_digit()) || ["hundred", "thousand", "million", "billion", "trillion"].contains(&w[0])))
    };
    let (dollars, money) = match spoken {
        Spoken::Japanese => (has(&["ドル"]), has(&["円"]).then_some("yên")),
        Spoken::Korean => (has(&["달러", "불"]), has(&["원"]).then_some("won")),
        Spoken::Chinese => (has(&["美元", "美金", "欧元", "日元", "韩元", "港元"]), has(&["元", "块钱", "人民币"]).then_some("tệ")),
        Spoken::English => {
            let money = if word(&["yen"]) {
                Some("yên")
            } else if word(&["yuan", "RMB", "renminbi"]) {
                Some("tệ")
            } else {
                after_number("won").then_some("won")
            };
            (word(&["dollar", "dollars", "USD"]) || original.contains('$'), money)
        }
    };
    money.filter(|_| !dollars)
}

/// The small models like to turn other money into dollars, which is wrong by a factor of 7 to 1400.
fn keep_currency(vietnamese: &str, right: &str) -> String {
    for wrong in ["đô la Mỹ", "Mỹ kim", "đô la", "đô-la", "USD", "đô", "đồng", "$"] {
        if let Some(at) = vietnamese.find(wrong) {
            let (before, after) = (&vietnamese[..at], &vietnamese[at + wrong.len()..]);
            // An amount, and not a part of a longer word.
            let amount = before.trim_end().ends_with(|c: char| c.is_ascii_digit()) || ["nghìn", "ngàn", "triệu", "tỷ", "tỉ"].iter().any(|w| before.trim_end().ends_with(w));
            if amount && !after.starts_with(char::is_alphabetic) {
                return format!("{before}{right}{after}");
            }
        }
    }
    vietnamese.to_string()
}

/// Sentences of a text in any of the languages, with their signs at the end.
fn split(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.last_mut().unwrap().push(c);
        // "3.5" and "?!" go on.
        let over = match c {
            '。' | '！' | '？' => !chars.peek().is_some_and(|n| "。！？」』".contains(*n)),
            '.' | '!' | '?' => chars.peek().is_some_and(|n| n.is_whitespace()) && is_end(out.last().unwrap()),
            _ => false,
        };
        if over {
            out.push(String::new());
        }
    }
    out.iter().map(|s| s.trim().to_string()).filter(|s| s.chars().any(char::is_alphanumeric)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences() {
        assert_eq!(split("傘が風で舞い。看板も倒れた！本当？"), ["傘が風で舞い。", "看板も倒れた！", "本当？"]);
        assert_eq!(split("本当！？ すごい。"), ["本当！？", "すごい。"]);
        assert_eq!(split("Mr. Sato paid 3.5 yen. Really? Yes."), ["Mr. Sato paid 3.5 yen.", "Really?", "Yes."]);
        assert_eq!(split("비가 옵니다. 우산이 있어요?"), ["비가 옵니다.", "우산이 있어요?"]);
        assert_eq!(split("今天下雨。你有伞吗？"), ["今天下雨。", "你有伞吗？"]);
        assert!(split(" 。. ").is_empty());
    }

    #[test]
    fn money_stays_the_same_money() {
        use Spoken::*;
        let fix = |original: &str, spoken, vietnamese: &str| currency(original, spoken).map_or(vietnamese.to_string(), |c| keep_currency(vietnamese, c));
        assert_eq!(fix("1回の打ち上げ費用がおよそ100億円", Japanese, "Giá 10 tỷ Mỹ kim."), "Giá 10 tỷ yên.");
        assert_eq!(fix("100億円", Japanese, "Giá 10 tỷ $ một lần"), "Giá 10 tỷ yên một lần");
        assert_eq!(fix("100億円", Japanese, "Giá 10 tỷ yên, đô thị"), "Giá 10 tỷ yên, đô thị");
        assert_eq!(fix("10ドルは1500円です", Japanese, "10 đô la"), "10 đô la");
        assert_eq!(fix("작년에 10억 원을 투자했습니다.", Korean, "một tỷ đô la."), "một tỷ won.");
        assert_eq!(fix("去年投资了十亿元。", Chinese, "một tỷ đô la"), "một tỷ tệ");
        assert_eq!(fix("五百美元", Chinese, "500 đô la"), "500 đô la");
        assert_eq!(fix("It sold for 3 million yuan.", English, "3 triệu đô năm ngoái"), "3 triệu tệ năm ngoái");
        assert_eq!(fix("They invested 10 billion won.", English, "10 tỷ đô"), "10 tỷ won");
        assert_eq!(fix("He won 200 bucks.", English, "200 đô"), "200 đô");
    }
}
