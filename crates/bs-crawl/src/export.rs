//! Bounded streaming export writer flushing [`CrawlItem`]s directly to disk.

use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    path::PathBuf,
};

use bs_core::error::{BeastError, Result};
use tokio::{sync::mpsc, task::JoinHandle};

use crate::types::{CrawlFormat, CrawlItem};

/// Handle to a bounded background export pipeline fed by a `tokio::sync::mpsc` channel.
pub struct ExportHandle {
    tx: mpsc::Sender<CrawlItem>,
    join: JoinHandle<Result<u64>>,
}

impl ExportHandle {
    /// Spawns a bounded streaming exporter with channel `capacity`.
    ///
    /// When `output_path` is `None`, received items are counted and dropped immediately
    /// without disk I/O or in-memory accumulation. When `append` is `true`, existing
    /// output files are appended to (suppressing duplicate CSV headers).
    pub fn spawn(
        output_path: Option<PathBuf>,
        format: CrawlFormat,
        capacity: usize,
        append: bool,
    ) -> Result<Self> {
        let (tx, mut rx) = mpsc::channel::<CrawlItem>(capacity.max(1));

        let join = tokio::task::spawn_blocking(move || -> Result<u64> {
            let mut writer = match output_path {
                Some(path) => Some(DiskWriter::open(path, format, append)?),
                None => None,
            };

            let mut written = 0_u64;
            while let Some(item) = rx.blocking_recv() {
                if let Some(w) = writer.as_mut() {
                    w.write_item(&item)?;
                    written += 1;
                    if written.is_multiple_of(8) || rx.is_empty() {
                        w.flush()?;
                    }
                } else {
                    written += 1;
                }
            }

            if let Some(mut w) = writer {
                w.flush()?;
            }
            Ok(written)
        });

        Ok(Self { tx, join })
    }

    /// Returns a cloneable bounded sender for worker tasks.
    #[must_use]
    pub fn sender(&self) -> mpsc::Sender<CrawlItem> {
        self.tx.clone()
    }

    /// Closes the export channel and waits for all buffered items to flush to disk.
    pub async fn finish(self) -> Result<u64> {
        drop(self.tx);
        self.join.await.map_err(|e| {
            BeastError::Io(std::io::Error::other(format!("export task panicked: {e}")))
        })?
    }
}

struct DiskWriter {
    format: CrawlFormat,
    buf: BufWriter<File>,
}

impl DiskWriter {
    fn open(path: PathBuf, format: CrawlFormat, append: bool) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let file = if append {
            OpenOptions::new().create(true).append(true).open(&path)?
        } else {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&path)?
        };

        let existing_len = file.metadata()?.len();
        let mut buf = BufWriter::with_capacity(64 * 1024, file);
        if format == CrawlFormat::Csv && existing_len == 0 {
            buf.write_all(
                b"url,canonical_url,idempotency_key,status,depth,title,content,links_count,fetched_at_ms\n",
            )?;
        }

        Ok(Self { format, buf })
    }

    fn write_item(&mut self, item: &CrawlItem) -> Result<()> {
        match self.format {
            CrawlFormat::Jsonl => {
                serde_json::to_writer(&mut self.buf, item)
                    .map_err(|e| BeastError::Io(std::io::Error::other(e)))?;
                self.buf.write_all(b"\n")?;
            }
            CrawlFormat::Csv => {
                write_csv_field(&mut self.buf, &item.url)?;
                self.buf.write_all(b",")?;
                write_csv_field(&mut self.buf, &item.canonical_url)?;
                self.buf.write_all(b",")?;
                write_csv_field(&mut self.buf, &item.idempotency_key)?;
                self.buf.write_all(b",")?;
                write!(self.buf, "{},{},", item.status, item.depth)?;
                write_csv_field(&mut self.buf, &item.title)?;
                self.buf.write_all(b",")?;
                write_csv_field(&mut self.buf, &item.content)?;
                writeln!(self.buf, ",{},{}", item.links_count, item.fetched_at_ms)?;
            }
            CrawlFormat::Markdown => {
                let heading = if item.title.trim().is_empty() {
                    item.url.as_str()
                } else {
                    item.title.as_str()
                };
                writeln!(self.buf, "## {heading}")?;
                writeln!(self.buf, "- URL: {}", item.url)?;
                writeln!(self.buf, "- Status: {}", item.status)?;
                writeln!(self.buf, "- Depth: {}\n", item.depth)?;
                if !item.content.is_empty() {
                    self.buf.write_all(item.content.as_bytes())?;
                    if !item.content.ends_with('\n') {
                        self.buf.write_all(b"\n")?;
                    }
                }
                self.buf.write_all(b"\n---\n\n")?;
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        self.buf.flush()?;
        Ok(())
    }
}

fn write_csv_field(out: &mut impl Write, val: &str) -> Result<()> {
    let needs_quotes = val
        .bytes()
        .any(|b| matches!(b, b',' | b'"' | b'\n' | b'\r'));
    if !needs_quotes {
        out.write_all(val.as_bytes())?;
        return Ok(());
    }
    out.write_all(b"\"")?;
    for byte in val.bytes() {
        if byte == b'"' {
            out.write_all(b"\"\"")?;
        } else {
            out.write_all(&[byte])?;
        }
    }
    out.write_all(b"\"")?;
    Ok(())
}
