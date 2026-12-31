//! The models: which files, where they come from, and downloading them.
//!
//! Every file is pinned to one version and checked before it is used, so a changed or damaged download never runs.

use crate::config::{Quality, Spoken};
use crate::i18n::{tr, trf};
use crate::system;
use sha2::{Digest, Sha256};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub struct File {
    /// Below https://huggingface.co/. What ends with `.gz` is unpacked.
    url: &'static str,
    size: u64,
    /// Of the download.
    sha256: &'static str,
    /// Below the folder of the models.
    path: &'static str,
}

/// Tells speech from silence, in every language.
const PAUSES: &[File] = &[
    File {
        url: "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/silero_vad.onnx.gz",
        size: 1936861,
        sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
        path: "speech/silero_vad.onnx",
    },
];

/// Speech recognition.
const JAPANESE: &[File] = &[
    File {
        url: "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/ja.tzf.gz",
        size: 38764152,
        sha256: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7",
        path: "speech/ja.tzf",
    },
];

const ENGLISH: &[File] = &[
    File {
        url: "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/en-es-it-pt.tzf.gz",
        size: 32201841,
        sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
        path: "speech/en-es-it-pt.tzf",
    },
];

const KOREAN: &[File] = &[
    File {
        url: "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/ko.tzf.gz",
        size: 37771646,
        sha256: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0",
        path: "speech/ko.tzf",
    },
];

const CHINESE: &[File] = &[
    File {
        url: "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/zh.tzf.gz",
        size: 37248428,
        sha256: "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59",
        path: "speech/zh.tzf",
    },
];

/// The small translations.
const JAPANESE_ENGLISH: &[File] = &[
    File {
        url: "pankotaro/fugumt-ja-en-ct2-int8/resolve/791ad4b3304250f06c1da4fb92258dfaf1483df4/config.json",
        size: 233,
        sha256: "72901fbd8abd89fb5cf4a388f26fc681f5c4c58a1e1a88b30b879f107270e7ee",
        path: "light/ja-en/config.json",
    },
    File {
        url: "pankotaro/fugumt-ja-en-ct2-int8/resolve/791ad4b3304250f06c1da4fb92258dfaf1483df4/model.bin",
        size: 61622739,
        sha256: "d024a5c05ee549c08032b8c7aec5950b3e6da28514d153f56ceb705e49199e56",
        path: "light/ja-en/model.bin",
    },
    File {
        url: "pankotaro/fugumt-ja-en-ct2-int8/resolve/791ad4b3304250f06c1da4fb92258dfaf1483df4/shared_vocabulary.json",
        size: 680245,
        sha256: "8ec24c01d9ef082bc8d1d888b42aee197b1d48589ee43b22d8884fc86a2d8bc9",
        path: "light/ja-en/shared_vocabulary.json",
    },
    File {
        url: "pankotaro/fugumt-ja-en-ct2-int8/resolve/791ad4b3304250f06c1da4fb92258dfaf1483df4/source.spm",
        size: 796876,
        sha256: "2b75a55d81ba5be08d5cc971eecbb03d8efaf66382f2a4f9f0a5fe2fca2b6741",
        path: "light/ja-en/source.spm",
    },
    File {
        url: "pankotaro/fugumt-ja-en-ct2-int8/resolve/791ad4b3304250f06c1da4fb92258dfaf1483df4/target.spm",
        size: 796876,
        sha256: "2b75a55d81ba5be08d5cc971eecbb03d8efaf66382f2a4f9f0a5fe2fca2b6741",
        path: "light/ja-en/target.spm",
    },
];

const KOREAN_ENGLISH: &[File] = &[
    File {
        url: "Younicorn/opus-mt-ko-en-CT2/resolve/c33f47c508825e2c9bc2adc9a78576f4e69e4238/int8_float16/config.json",
        size: 233,
        sha256: "72901fbd8abd89fb5cf4a388f26fc681f5c4c58a1e1a88b30b879f107270e7ee",
        path: "light/ko-en/config.json",
    },
    File {
        url: "Younicorn/opus-mt-ko-en-CT2/resolve/c33f47c508825e2c9bc2adc9a78576f4e69e4238/int8_float16/model.bin",
        size: 78716739,
        sha256: "aaecb87818a094b92ccedb02755508386ca262542260c98e05d9fccf8a07d768",
        path: "light/ko-en/model.bin",
    },
    File {
        url: "Younicorn/opus-mt-ko-en-CT2/resolve/c33f47c508825e2c9bc2adc9a78576f4e69e4238/int8_float16/shared_vocabulary.json",
        size: 1470963,
        sha256: "6c7c0e1d4792dbaf9d89e06eb28322d2351082b08bc5209bf54049efce29d196",
        path: "light/ko-en/shared_vocabulary.json",
    },
    File {
        url: "Younicorn/opus-mt-ko-en-CT2/resolve/c33f47c508825e2c9bc2adc9a78576f4e69e4238/int8_float16/source.spm",
        size: 841805,
        sha256: "c9496f7c2be9aecb84c751ae9f35a875915dde8e3892f652a5c76811ab2a0f49",
        path: "light/ko-en/source.spm",
    },
    File {
        url: "Younicorn/opus-mt-ko-en-CT2/resolve/c33f47c508825e2c9bc2adc9a78576f4e69e4238/int8_float16/target.spm",
        size: 813126,
        sha256: "f1531ac8576fe64267dfca0dc33950a6e9a2d3fd9e05346558ad7ea5ee0e65bf",
        path: "light/ko-en/target.spm",
    },
];

const CHINESE_ENGLISH: &[File] = &[
    File {
        url: "sankity/opus-mt-zh-en-ct2-int8/resolve/f3fc5a7b4c5c4775ae881b32a89642e765ff591f/config.json",
        size: 287,
        sha256: "8aea4e5df7a25e824bdeb73b97f969c56ef13e1cd6ff74cd64f886311099daa8",
        path: "light/zh-en/config.json",
    },
    File {
        url: "sankity/opus-mt-zh-en-ct2-int8/resolve/f3fc5a7b4c5c4775ae881b32a89642e765ff591f/model.bin",
        size: 79567635,
        sha256: "e4955858cae9542bef37424a9b79720e3db2f32501fe62264c0cd3eac6319777",
        path: "light/zh-en/model.bin",
    },
    File {
        url: "sankity/opus-mt-zh-en-ct2-int8/resolve/f3fc5a7b4c5c4775ae881b32a89642e765ff591f/shared_vocabulary.json",
        size: 1303998,
        sha256: "acbf13516c56af2bb78ebdb770c2e4648fd8232ddd17af75298119cbfa7ee33d",
        path: "light/zh-en/shared_vocabulary.json",
    },
    File {
        url: "sankity/opus-mt-zh-en-ct2-int8/resolve/f3fc5a7b4c5c4775ae881b32a89642e765ff591f/source.spm",
        size: 804677,
        sha256: "e27a3a1b539f4959ec72ea60e453f49156289f95d4e6000b29332efc45616203",
        path: "light/zh-en/source.spm",
    },
    File {
        url: "sankity/opus-mt-zh-en-ct2-int8/resolve/f3fc5a7b4c5c4775ae881b32a89642e765ff591f/target.spm",
        size: 806530,
        sha256: "6a881f4717cd7265f53fea54fd3dc689c767c05338fac7a4590f3088cb2d7855",
        path: "light/zh-en/target.spm",
    },
];

const ENGLISH_VIETNAMESE: &[File] = &[
    File {
        url: "dekthedev/opus-mt-en-vi-ct2-int8/resolve/c22547827b876e8ee939d6a9363965e5c9f769e1/config.json",
        size: 189,
        sha256: "4244772990e30069563e3ddfb4ad6dc95bdfd2ac3de667ea8858c9b0a8433fa8",
        path: "light/en-vi/config.json",
    },
    File {
        url: "dekthedev/opus-mt-en-vi-ct2-int8/resolve/c22547827b876e8ee939d6a9363965e5c9f769e1/model.bin",
        size: 73683276,
        sha256: "53a1d87fbcdfe1b95e51a8da90b673208895fc986507b68dcd4a8031ca54676c",
        path: "light/en-vi/model.bin",
    },
    File {
        url: "dekthedev/opus-mt-en-vi-ct2-int8/resolve/c22547827b876e8ee939d6a9363965e5c9f769e1/shared_vocabulary.json",
        size: 935068,
        sha256: "5f2a279e57b170f567fb605bd44fb40f8ed22f73a06648eefa9b877831e95a3e",
        path: "light/en-vi/shared_vocabulary.json",
    },
    File {
        url: "dekthedev/opus-mt-en-vi-ct2-int8/resolve/c22547827b876e8ee939d6a9363965e5c9f769e1/source.spm",
        size: 808612,
        sha256: "fdd9ab486ca8ea060967105e30db7d8928729c78a67448711d2dd7c3153b37cd",
        path: "light/en-vi/source.spm",
    },
    File {
        url: "dekthedev/opus-mt-en-vi-ct2-int8/resolve/c22547827b876e8ee939d6a9363965e5c9f769e1/target.spm",
        size: 756198,
        sha256: "fb8ad63c818f073c246952c91b2cb1f16aa30728bf51b5c179b8481bc0e20bb5",
        path: "light/en-vi/target.spm",
    },
];

const BEST: &[File] = &[
    File {
        url: "OpenNMT/nllb-200-distilled-1.3B-ct2-int8/resolve/70f572adafa4794890ce7826156a4209717855af/config.json",
        size: 1071,
        sha256: "bb11352c2579e31d4251500cd3d813beb6ab083c8a60268db52e9698c1c9cda2",
        path: "best/config.json",
    },
    File {
        url: "OpenNMT/nllb-200-distilled-1.3B-ct2-int8/resolve/70f572adafa4794890ce7826156a4209717855af/model.bin",
        size: 1377755738,
        sha256: "89dc4b9eb7f4dcd3ff36023c9b1c55fcecb47ddc0df97ab31b068ef9cf194940",
        path: "best/model.bin",
    },
    File {
        url: "OpenNMT/nllb-200-distilled-1.3B-ct2-int8/resolve/70f572adafa4794890ce7826156a4209717855af/shared_vocabulary.json",
        size: 5921176,
        sha256: "af53bfd0e6f726209e7325e45b87ab3b14e5856f7d42d7b9be91de3287c45267",
        path: "best/shared_vocabulary.json",
    },
    File {
        url: "facebook/nllb-200-distilled-600M/resolve/f8d333a098d19b4fd9a8b18f94170487ad3f821d/sentencepiece.bpe.model",
        size: 4852054,
        sha256: "14bb8dfb35c0ffdea7bc01e56cea38b9e3d5efcdcb9c251d6b40538e1aab555a",
        path: "best/sentencepiece.model",
    },
];

/// `~/.local/share/jimaku`
pub fn home() -> PathBuf {
    system::folder("XDG_DATA_HOME", system::data)
}

/// The file of the recognizer, and the name of the language in it.
pub fn recognizer(spoken: Spoken) -> (&'static str, &'static str) {
    match spoken {
        Spoken::Japanese => (JAPANESE[0].path, "ja"),
        Spoken::English => (ENGLISH[0].path, "en"),
        Spoken::Korean => (KOREAN[0].path, "ko"),
        // Without the second half it sometimes writes the traditional characters.
        Spoken::Chinese => (CHINESE[0].path, "zh-Hans"),
    }
}

fn needed(spoken: Spoken, quality: Quality) -> impl Iterator<Item = &'static File> {
    let (speech, english) = match spoken {
        Spoken::Japanese => (JAPANESE, JAPANESE_ENGLISH),
        Spoken::English => (ENGLISH, &[][..]),
        Spoken::Korean => (KOREAN, KOREAN_ENGLISH),
        Spoken::Chinese => (CHINESE, CHINESE_ENGLISH),
    };
    let (first, second) = match quality {
        Quality::Light => (english, ENGLISH_VIETNAMESE),
        Quality::Best => (BEST, &[][..]),
    };
    PAUSES.iter().chain(speech).chain(first).chain(second)
}

/// A file only gets its name after it was checked, so being there is enough.
fn missing(home: &Path, spoken: Spoken, quality: Quality) -> Vec<&'static File> {
    needed(spoken, quality).filter(|f| !home.join(f.path).is_file()).collect()
}

pub fn is_ready(spoken: Spoken, quality: Quality) -> bool {
    missing(&home(), spoken, quality).is_empty()
}

/// Bytes still to download.
pub fn to_download(spoken: Spoken, quality: Quality) -> u64 {
    missing(&home(), spoken, quality).iter().map(|f| f.size).sum()
}

/// Ends the program when it is dropped, also after an error.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn part(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

fn length(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// Gets everything that is missing. Goes on where an earlier download stopped. `progress` gets a number from 0 to 1.
/// Blocks, so it belongs on a thread.
pub fn download(spoken: Spoken, quality: Quality, stop: &AtomicBool, progress: impl Fn(f32)) -> Result<(), String> {
    let home = home();
    let files = missing(&home, spoken, quality);
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut before = 0;
    for file in files {
        let target = home.join(file.path);
        let part = part(&target);
        target.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string())?;
        if length(&part) != file.size {
            fetch(file, &part, stop, |have| progress((before + have) as f32 / total as f32))?;
        }
        if let Err(e) = check(&part, file.sha256).and_then(|()| put(&part, &target, file.url.ends_with(".gz"))) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        before += file.size;
        progress(before as f32 / total as f32);
    }
    Ok(())
}

fn fetch(file: &File, part: &Path, stop: &AtomicBool, progress: impl Fn(u64)) -> Result<(), String> {
    // curl instead of a library: it is there, it is kept up to date by Ubuntu, and costs no memory here.
    let mut curl = Running(
        system::program("curl")
            .args(["-fsSL", "--retry", "5", "--retry-delay", "2", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30"])
            .args(["--proto", "=https", "-C", "-", "-o"])
            .arg(part)
            .arg(format!("https://huggingface.co/{}", file.url))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("curl: {e}"))?,
    );
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(tr("Download stopped"));
        }
        progress(length(part).min(file.size));
        match curl.0.try_wait().map_err(|e| e.to_string())? {
            Some(s) if s.success() => return Ok(()),
            Some(_) => return Err(tr("The download failed. Check the internet connection and try again.")),
            None => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

fn check(path: &Path, sha256: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    let (mut file, mut sum) = (std::fs::File::open(path).map_err(failed)?, Sha256::new());
    let mut part = vec![0; 1 << 20];
    loop {
        match file.read(&mut part).map_err(failed)? {
            0 => break,
            n => sum.update(&part[..n]),
        }
    }
    if sum.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == sha256 {
        return Ok(());
    }
    Err(trf("{} is damaged, try again", &[&path.file_stem().unwrap_or_default().to_string_lossy()]))
}

fn put(part: &Path, target: &Path, packed: bool) -> Result<(), String> {
    let unpack = || -> std::io::Result<()> {
        if !packed {
            return std::fs::rename(part, target);
        }
        let new = target.with_extension("new");
        let mut to = BufWriter::new(std::fs::File::create(&new)?);
        std::io::copy(&mut flate2::bufread::GzDecoder::new(BufReader::new(std::fs::File::open(part)?)), &mut to)?;
        to.flush()?;
        std::fs::rename(&new, target)?;
        std::fs::remove_file(part)
    };
    unpack().map_err(|e| format!("{}: {e}", target.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_is_refused_and_a_good_one_unpacked() {
        let dir = std::env::temp_dir().join(format!("jimaku-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (part, target) = (dir.join("a.part"), dir.join("a.bin"));
        let mut gz = flate2::write::GzEncoder::new(std::fs::File::create(&part).unwrap(), flate2::Compression::fast());
        gz.write_all(b"model").unwrap();
        gz.finish().unwrap();
        assert!(check(&part, &"0".repeat(64)).is_err());
        put(&part, &target, true).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"model");
        // printf model | sha256sum
        check(&target, "9372c470eeadd5ecd9c3c74c2b3cb633f8e2f2fad799250a0f70d652b6b825e4").unwrap();
        assert!(!part.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn files_are_pinned() {
        for (spoken, quality) in Spoken::ALL.into_iter().flat_map(|s| [(s, Quality::Light), (s, Quality::Best)]) {
            assert!(needed(spoken, quality).any(|f| f.path == recognizer(spoken).0));
            for f in needed(spoken, quality) {
                assert_eq!(f.sha256.len(), 64);
                assert!(!f.url.contains("/main/") && f.size > 0 && !f.path.contains(".."));
            }
        }
    }

    /// Into `XDG_DATA_HOME`, so give it a folder for tests.
    #[test]
    #[ignore = "downloads 440 MB"]
    fn downloads_the_light_models() {
        for spoken in Spoken::ALL {
            download(spoken, Quality::Light, &AtomicBool::new(false), |p| assert!((0.0..=1.0).contains(&p))).unwrap();
            assert!(is_ready(spoken, Quality::Light) && to_download(spoken, Quality::Light) == 0);
        }
    }
}
