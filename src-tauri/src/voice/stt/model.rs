//! Check only exact, pre-provisioned inputs from the application resource tree.
use super::Problem;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

const MODEL: &str = include_str!("pins/model.txt");
pub(super) const MODEL_DIRECTORY: &str = "vosk-model-small-en-in-0.4";

fn bad<T>() -> Result<T, Problem> {
    Err(Problem::ModelUnavailable)
}

fn plain(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false; // Reject junctions and other reparse points.
        }
    }
    !m.file_type().is_symlink()
}

fn metadata(path: &Path) -> Result<fs::Metadata, Problem> {
    let m = fs::symlink_metadata(path).map_err(|_| Problem::ModelUnavailable)?;
    if !plain(&m) {
        return bad();
    }
    Ok(m)
}

pub(super) fn model(root: &Path) -> Result<(), Problem> {
    verify(root, MODEL)
}

pub(super) fn verify(root: &Path, manifest: &str) -> Result<(), Problem> {
    if !root.is_absolute() || !metadata(root)?.is_dir() {
        return bad();
    }
    let entries: Vec<_> = manifest
        .lines()
        .map(|line| {
            let mut cols = line.splitn(3, ' ');
            let hash = cols.next().ok_or(Problem::ModelUnavailable)?;
            let size = cols
                .next()
                .ok_or(Problem::ModelUnavailable)?
                .parse::<u64>()
                .map_err(|_| Problem::ModelUnavailable)?;
            let path = cols.next().ok_or(Problem::ModelUnavailable)?;
            Ok((hash, size, path))
        })
        .collect::<Result<_, Problem>>()?;
    let mut directories = vec![root.to_owned()];
    let mut seen = 0;
    while let Some(dir) = directories.pop() {
        for item in fs::read_dir(&dir).map_err(|_| Problem::ModelUnavailable)? {
            let path = item.map_err(|_| Problem::ModelUnavailable)?.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|_| Problem::ModelUnavailable)?
                .to_str()
                .ok_or(Problem::ModelUnavailable)?
                .replace('\\', "/");
            let m = metadata(&path)?;
            if m.is_dir() {
                let prefix = format!("{relative}/");
                if !entries.iter().any(|(_, _, f)| f.starts_with(&prefix)) {
                    return bad();
                }
                directories.push(path);
                continue;
            }
            let &(hash, size, _) = entries
                .iter()
                .find(|(_, _, f)| *f == relative)
                .ok_or(Problem::ModelUnavailable)?;
            if !m.is_file() || m.len() != size {
                return bad();
            }
            let mut file = fs::File::open(&path).map_err(|_| Problem::ModelUnavailable)?;
            let mut digest = Sha256::new();
            let mut bytes = [0; 65536];
            let mut remaining = size;
            while remaining > 0 {
                let limit = remaining.min(bytes.len() as u64) as usize;
                let count = file
                    .read(&mut bytes[..limit])
                    .map_err(|_| Problem::ModelUnavailable)?;
                if count == 0 {
                    return bad();
                }
                digest.update(&bytes[..count]);
                remaining -= count as u64;
            }
            if file
                .read(&mut bytes[..1])
                .map_err(|_| Problem::ModelUnavailable)?
                != 0
                || hash != format!("{:x}", digest.finalize())
            {
                return bad();
            }
            seen += 1;
        }
    }
    if seen != entries.len() {
        return bad();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_modified_and_unexpected_model_files_are_rejected() {
        let base =
            std::env::temp_dir().join(format!("seam-stt-model-check-{}", std::process::id()));
        let hash = format!("{:x}", Sha256::digest(b"test"));
        let manifest = format!("{hash} 4 pinned");
        assert!(matches!(
            verify(&base, &manifest),
            Err(Problem::ModelUnavailable)
        ));
        fs::create_dir(&base).unwrap();
        let pinned = base.join("pinned");
        fs::write(&pinned, b"test").unwrap();
        assert!(verify(&base, &manifest).is_ok());
        fs::write(&pinned, b"oops").unwrap();
        assert!(matches!(
            verify(&base, &manifest),
            Err(Problem::ModelUnavailable)
        ));
        fs::write(&pinned, b"test").unwrap();
        fs::write(base.join("extra"), b"unexpected").unwrap();
        assert!(matches!(
            verify(&base, &manifest),
            Err(Problem::ModelUnavailable)
        ));
        fs::remove_dir_all(&base).unwrap();
    }
}
