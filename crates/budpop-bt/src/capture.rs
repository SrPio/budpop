//! Records raw advertisements to a JSON Lines file.
//!
//! Used to learn the advertisement format of headsets whose protocol is not
//! documented. Addresses are replaced by a salted tag so a capture can be
//! shared without exposing the device's Bluetooth address.

use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::advert::{to_hex, RawAdvertisement};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRecord {
    /// Milliseconds since the capture started.
    pub t: u64,
    /// Stable per capture, anonymised address tag.
    pub tag: String,
    pub rssi: i16,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Company id (hex) -> payload (hex).
    pub manufacturer: Vec<(String, String)>,
    /// 16-bit service UUID (hex) -> payload (hex).
    pub service: Vec<(String, String)>,
}

pub struct CaptureWriter {
    path: PathBuf,
    out: BufWriter<File>,
    started_ms: u64,
    salt: u64,
    count: usize,
}

impl CaptureWriter {
    pub fn create(path: impl AsRef<Path>, started_ms: u64) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(Self {
            out: BufWriter::new(File::create(&path)?),
            path,
            started_ms,
            salt: started_ms ^ 0x9E37_79B9_7F4A_7C15,
            count: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Writes a free form note line, e.g. a step of the capture wizard.
    pub fn note(&mut self, now_ms: u64, text: &str) -> std::io::Result<()> {
        let line = serde_json::json!({ "t": now_ms.saturating_sub(self.started_ms), "note": text });
        writeln!(self.out, "{line}")
    }

    pub fn write(&mut self, adv: &RawAdvertisement) -> std::io::Result<()> {
        // Skip advertisements without any payload we could learn from.
        if adv.manufacturer_data.is_empty() && adv.service_data.is_empty() {
            return Ok(());
        }
        let record = self.record(adv);
        serde_json::to_writer(&mut self.out, &record)?;
        self.out.write_all(b"\n")?;
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> std::io::Result<PathBuf> {
        self.out.flush()?;
        Ok(self.path)
    }

    fn record(&self, adv: &RawAdvertisement) -> CaptureRecord {
        let mut hasher = DefaultHasher::new();
        (self.salt, adv.address).hash(&mut hasher);
        CaptureRecord {
            t: adv.timestamp_ms.saturating_sub(self.started_ms),
            tag: format!("{:08x}", hasher.finish() as u32),
            rssi: adv.rssi,
            name: adv.local_name.clone(),
            manufacturer: adv
                .manufacturer_data
                .iter()
                .map(|(id, data)| (format!("{id:04x}"), to_hex(data)))
                .collect(),
            service: adv
                .service_data
                .iter()
                .map(|(id, data)| (format!("{id:04x}"), to_hex(data)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_anonymised_lines() {
        let dir = std::env::temp_dir().join(format!("budpop-capture-{}", std::process::id()));
        let path = dir.join("test.jsonl");
        let mut writer = CaptureWriter::create(&path, 1_000).unwrap();
        let adv = RawAdvertisement {
            address: 0xAABB_CCDD_EEFF,
            rssi: -42,
            local_name: "Redmi Buds".into(),
            manufacturer_data: vec![(0x038F, vec![1, 2, 3])],
            service_data: vec![],
            timestamp_ms: 1_500,
        };
        writer.write(&adv).unwrap();
        writer.write(&RawAdvertisement::default()).unwrap();
        writer.note(2_000, "lid open").unwrap();
        assert_eq!(writer.count(), 1);
        let path = writer.finish().unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"038f\",\"010203\""));
        assert!(lines[0].contains("\"t\":500"));
        assert!(!lines[0].to_lowercase().contains("aabbccddeeff"));
        assert!(lines[1].contains("lid open"));
        std::fs::remove_dir_all(dir).ok();
    }
}
