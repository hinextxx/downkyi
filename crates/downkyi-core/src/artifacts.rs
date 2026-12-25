//! Checkpoints for completed outputs. A failed mux or interrupted write never
//! creates a receipt. Only a retry reads the file back to verify its digest.
use crate::{Error, Result, model::Publication, transfer};
use std::path::{Path, PathBuf};
use tokio::fs;

fn receipt(path: &Path) -> PathBuf {
    let mut file = path.as_os_str().to_owned();
    file.push(".verified");
    PathBuf::from(file)
}

pub async fn directory(path: &Path) -> Result<()> {
    match fs::create_dir(path).await {
        Ok(()) => Ok(()),
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(path).await?.is_dir() =>
        {
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

pub async fn valid(path: &Path) -> Result<bool> {
    let meta = match fs::symlink_metadata(path).await {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Err(Error::Conflict("临时文件已被替换，已停止写入".into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let signature = receipt(path);
    match fs::symlink_metadata(&signature).await {
        Ok(m) if m.is_file() && m.len() == 64 && meta.len() > 0 => {
            Ok(fs::read(signature).await? == transfer::hash_file(path).await?.1.as_bytes())
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub async fn verify(path: &Path) -> Result<()> {
    let (size, digest) = transfer::hash_file(path).await?;
    if size == 0 {
        return Err(Error::Media("输出文件为空".into()));
    }
    fs::write(receipt(path), digest).await?;
    Ok(())
}

pub async fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    let temp = path.with_extension("writing");
    fs::write(&temp, bytes).await?;
    fs::rename(temp, path).await?;
    verify(path).await
}

pub fn output(staged: PathBuf, target: PathBuf) -> Publication {
    Publication { staged, target }
}
