use crate::{tasks::Target, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const MAX_FILE: u64 = 2 * 1024 * 1024;

pub struct Document {
    pub path: PathBuf,
    pub text: String,
    pub target: Option<Target>,
    original: String,
    crlf: bool,
}

impl Document {
    pub fn open(path: &Path) -> Result<Self> {
        let path = path.canonicalize()?;
        let meta = path.metadata()?;
        if !meta.is_file() || meta.len() > MAX_FILE {
            return Err("Open a regular UTF-8 file up to 2 MiB".into());
        }
        let original = fs::read_to_string(&path)?;
        if original.contains('\0') {
            return Err("Binary file detected".into());
        }
        let crlf = original.contains("\r\n") && !original.replace("\r\n", "").contains('\n');
        let text = if crlf {
            original.replace("\r\n", "\n")
        } else {
            original.clone()
        };
        let target = Target::choices(&path).first().copied();
        Ok(Self {
            path,
            text,
            original,
            target,
            crlf,
        })
    }

    pub fn dirty(&self) -> bool {
        if self.crlf {
            self.text.replace('\n', "\r\n") != self.original
        } else {
            self.text != self.original
        }
    }

    pub fn save(&mut self) -> Result<()> {
        // Compare even before running a clean tab. Never execute unseen disk changes.
        if fs::read_to_string(&self.path)? != self.original {
            return Err("File changed on disk. Copy your edits and reopen the file before saving or running.".into());
        }
        if !self.dirty() {
            return Ok(());
        }
        let content = if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        if content.len() as u64 > MAX_FILE {
            return Err("File exceeds 2 MiB. Shorten it before saving.".into());
        }
        let permissions = self.path.metadata()?.permissions();
        if permissions.readonly() {
            return Err("File is read-only".into());
        }
        // Keep the temporary file on the same filesystem for an atomic rename.
        let mut temp = NamedTempFile::new_in(self.path.parent().unwrap())?;
        temp.write_all(content.as_bytes())?;
        temp.as_file().set_permissions(permissions)?;
        temp.as_file().sync_all()?;
        temp.persist(&self.path)?;
        self.original = content;
        Ok(())
    }

    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_crlf_and_detects_external_change() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("file.py");
        fs::write(&path, "a\r\n")?;
        let mut doc = Document::open(&path)?;
        assert!(!doc.dirty());
        doc.text.push_str("β\n");
        assert!(doc.dirty());
        doc.save()?;
        assert_eq!(fs::read_to_string(&path)?, "a\r\nβ\r\n");
        fs::write(&path, "other")?;
        assert!(doc.save().is_err());
        doc.text.push('!');
        assert!(doc.save().is_err());
        assert_eq!(fs::read_to_string(path)?, "other");
        Ok(())
    }
    #[test]
    fn rejects_binary_and_oversize() -> Result<()> {
        let f = NamedTempFile::new()?;
        fs::write(f.path(), [0, 1, 2])?;
        assert!(Document::open(f.path()).is_err());
        f.as_file().set_len(MAX_FILE + 1)?;
        assert!(Document::open(f.path()).is_err());
        Ok(())
    }
}
