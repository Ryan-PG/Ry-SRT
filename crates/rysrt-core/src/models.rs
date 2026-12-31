use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const HF_MODELS_BASE: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/";
pub const SILERO_VAD_NAME: &str = "silero_vad.onnx";

#[derive(Debug, Clone)]
pub struct ModelPack {
    pub id: &'static str,
    pub label: &'static str,
    pub approx_mib: f64,
}

pub const CATALOG: &[ModelPack] = &[
    ModelPack {
        id: "en-fa",
        label: "Persian / English",
        approx_mib: 28.7,
    },
    ModelPack {
        id: "fa",
        label: "Persian",
        approx_mib: 28.5,
    },
    ModelPack {
        id: "en-ru-uk",
        label: "English / Russian / Ukrainian",
        approx_mib: 31.9,
    },
    ModelPack {
        id: "en-es-it-pt",
        label: "English / Spanish / Italian / Portuguese",
        approx_mib: 30.7,
    },
    ModelPack {
        id: "ar",
        label: "Arabic",
        approx_mib: 29.8,
    },
    ModelPack {
        id: "fr-de",
        label: "French / German",
        approx_mib: 30.8,
    },
    ModelPack {
        id: "tr-az",
        label: "Turkish / Azerbaijani",
        approx_mib: 29.9,
    },
    ModelPack {
        id: "hi-mr-ur",
        label: "Hindi / Marathi / Urdu",
        approx_mib: 30.4,
    },
    ModelPack {
        id: "zh",
        label: "Chinese",
        approx_mib: 35.5,
    },
    ModelPack {
        id: "ja",
        label: "Japanese",
        approx_mib: 32.0,
    },
    ModelPack {
        id: "ko",
        label: "Korean",
        approx_mib: 31.0,
    },
    ModelPack {
        id: "id-ms",
        label: "Indonesian / Malay",
        approx_mib: 29.9,
    },
    ModelPack {
        id: "pl-cs-sk",
        label: "Polish / Czech / Slovak",
        approx_mib: 30.3,
    },
    ModelPack {
        id: "nl-sv-no-da-is-af",
        label: "Dutch / Nordic / Afrikaans",
        approx_mib: 32.0,
    },
    ModelPack {
        id: "uz",
        label: "Uzbek",
        approx_mib: 32.6,
    },
    ModelPack {
        id: "en-km",
        label: "English / Khmer",
        approx_mib: 28.7,
    },
    ModelPack {
        id: "bg-sr-hr-bs-sl-mk",
        label: "South Slavic",
        approx_mib: 35.1,
    },
    ModelPack {
        id: "am",
        label: "Amharic",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "be",
        label: "Belarusian",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "bn",
        label: "Bengali",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "el",
        label: "Greek",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "gu-bn-pa-si-or-as",
        label: "Indic Pack",
        approx_mib: 32.0,
    },
    ModelPack {
        id: "he",
        label: "Hebrew",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "hu-fi-et",
        label: "Hungarian / Finnish / Estonian",
        approx_mib: 31.0,
    },
    ModelPack {
        id: "ka-hy",
        label: "Georgian / Armenian",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "kk-ky",
        label: "Kazakh / Kyrgyz",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "ku",
        label: "Kurdish",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "lt-lv",
        label: "Lithuanian / Latvian",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "mn",
        label: "Mongolian",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "my",
        label: "Burmese",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "ro-sq",
        label: "Romanian / Albanian",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "ta-te-kn-ml",
        label: "Dravidian Pack",
        approx_mib: 32.0,
    },
    ModelPack {
        id: "tg",
        label: "Tajik",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "th-lo",
        label: "Thai / Lao",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "tk",
        label: "Turkmen",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "tt-ba",
        label: "Tatar / Bashkir",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "vi",
        label: "Vietnamese",
        approx_mib: 30.0,
    },
    ModelPack {
        id: "yue",
        label: "Cantonese",
        approx_mib: 32.0,
    },
];

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("network error: {0}")]
    Http(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid or corrupt model file: {0}")]
    Invalid(String),
}

pub fn valid_model_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    valid_model_file_as(path, name)
}

pub fn valid_model_file_as(path: &Path, expected_name: &str) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() < 1000 {
        return false;
    }
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 3];
    if f.read(&mut magic).unwrap_or(0) < 1 {
        return false;
    }
    if expected_name.ends_with(".tzf") {
        &magic == b"TZF"
    } else if expected_name.ends_with(".onnx") {
        magic[0] == 0x08
    } else {
        false
    }
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn import_model(src: &Path, models_dir: &Path) -> Result<PathBuf, ModelError> {
    let name = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ModelError::Invalid("missing filename".into()))?;
    if !valid_model_file_as(src, name) {
        return Err(ModelError::Invalid(format!(
            "{name} is not a valid TZF/ONNX model"
        )));
    }
    fs::create_dir_all(models_dir)?;
    let dest = models_dir.join(name);
    let tmp = models_dir.join(format!("{name}.importing"));
    fs::copy(src, &tmp)?;
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

pub fn model_languages(model_path: &Path, vad_path: &Path) -> Result<Vec<String>, ModelError> {
    let asr_bytes = fs::read(model_path)?;
    let vad_bytes = fs::read(vad_path)?;
    let models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| ModelError::Invalid(e.to_string()))?;
    Ok(models.langs().iter().map(|s| (*s).to_string()).collect())
}

pub fn fetch_model<F>(
    models_dir: &Path,
    filename: &str,
    mut on_progress: F,
) -> Result<PathBuf, ModelError>
where
    F: FnMut(f32, &str),
{
    fs::create_dir_all(models_dir)?;
    let dest = models_dir.join(filename);
    if valid_model_file(&dest) {
        on_progress(1.0, "Ready");
        return Ok(dest);
    }
    let part = models_dir.join(format!("{filename}.part"));
    let unpacked = models_dir.join(format!("{filename}.unpacking"));

    let res = (|| -> Result<PathBuf, ModelError> {
        let url = format!("{HF_MODELS_BASE}{filename}.gz");
        let existing_len = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut req = ureq::get(&url);
        if existing_len > 0 {
            req = req.header("Range", &format!("bytes={existing_len}-"));
        }
        let resp = req.call().map_err(|e| ModelError::Http(e.to_string()))?;
        let status = resp.status().as_u16();
        let resuming = status == 206 && existing_len > 0;
        let content_len: u64 = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let total = if resuming {
            existing_len + content_len
        } else {
            content_len
        };

        let mut reader = resp.into_body().into_reader();
        let mut out = if resuming {
            fs::OpenOptions::new().append(true).open(&part)?
        } else {
            fs::File::create(&part)?
        };
        let mut buf = [0u8; 128 * 1024];
        let mut done: u64 = if resuming { existing_len } else { 0 };
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done += n as u64;
            let frac = if total > 0 {
                (done as f32 / total as f32).min(1.0)
            } else {
                0.0
            };
            on_progress(
                frac,
                &format!("{filename}: {:.1} MiB", done as f64 / 1_048_576.0),
            );
        }
        out.sync_all()?;
        drop(out);

        // Check gzip magic
        let mut f = fs::File::open(&part)?;
        let mut head = [0u8; 2];
        let read_n = f.read(&mut head)?;
        drop(f);

        if read_n == 2 && head == [0x1f, 0x8b] {
            let gz = fs::File::open(&part)?;
            let mut dec = GzDecoder::new(gz);
            let mut dst = fs::File::create(&unpacked)?;
            std::io::copy(&mut dec, &mut dst)?;
            dst.sync_all()?;
        } else {
            fs::rename(&part, &unpacked)?;
        }

        if !valid_model_file_as(&unpacked, filename) {
            return Err(ModelError::Invalid(filename.to_string()));
        }
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&unpacked, &dest)?;
        let _ = fs::remove_file(&part);
        on_progress(1.0, &format!("{filename}: ready"));
        Ok(dest)
    })();

    let _ = fs::remove_file(&unpacked);
    if res.is_err() {
        // Keep .part on network error so resume can continue, unless it's invalid
        if matches!(res, Err(ModelError::Invalid(_))) {
            let _ = fs::remove_file(&part);
        }
    }
    res
}
