use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use serde::Deserialize;
use sqlx::SqlitePool;
use tempfile::NamedTempFile;

use crate::domain::file::FileModel;
use crate::domain::id::IdModel;
use crate::infra::error::Result;

pub struct FileStore {
    db: SqlitePool,
    dir_path: Arc<Path>,
}

impl FileStore {
    pub fn new(db: SqlitePool, dir_path: Arc<Path>) -> Self {
        debug_assert!(dir_path.is_dir());
        debug_assert!(dir_path.exists());

        Self { db, dir_path }
    }

    pub async fn insert<P>(&self, id: IdModel, source_path: P) -> Result<FileModel>
    where
        P: AsRef<Path>,
    {
        let (size, path) = self.copy_and_hash_file(source_path)?;
        let size = size as u64;

        // Return existing record if path violates path's unique constraints
        let row = sqlx::query_as!(
            FileRow,
            "\
INSERT INTO files (id, path, size) VALUES (?, ?, ?) \
ON CONFLICT(path) DO UPDATE SET path = excluded.path \
RETURNING *",
            id,
            path.to_string_lossy(),
            i64::try_from(size).expect("Size should be less than i64::MAX")
        )
        .fetch_one(&self.db)
        .await?;

        let file = row.into_model();

        Ok(file)
    }

    pub async fn delete(&self, id: IdModel) -> Result<Option<FileModel>> {
        let row = sqlx::query_as!(
            FileRow,
            r#"DELETE FROM files WHERE id = ? RETURNING id as "id!", path, size"#,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let file = row.into_model();
        fs::remove_file(&file.path)?;

        remove_parents_while(&file.path, |p| p != self.dir_path.as_ref())?;

        Ok(Some(file))
    }

    fn copy_and_hash_file<P>(&self, source_path: P) -> io::Result<(usize, PathBuf)>
    where
        P: AsRef<Path>,
    {
        let from_file_path = source_path.as_ref();
        let to_dir_path = self.dir_path.as_ref();

        let mut from_file = File::open(from_file_path)?;
        let mut temp_to_file = NamedTempFile::new_in(to_dir_path)?;

        let mut reader = BufReader::new(&mut from_file);
        let mut writer = BufWriter::new(&mut temp_to_file);

        let (size, hash) = copy_and_hash_stream(&mut reader, &mut writer)?;

        writer.flush()?;
        drop(writer);
        temp_to_file.as_file().sync_all()?;

        let to_file_path = prepare_hash_based_path(to_dir_path, &hash, from_file_path.extension())?;

        temp_to_file.persist(&to_file_path)?;

        let parent_path = to_file_path
            .parent()
            .expect("Destination file path must have a parent directory");
        if let Ok(parent) = File::open(parent_path) {
            parent.sync_all()?;
        }

        Ok((size, to_file_path))
    }
}

#[derive(Deserialize)]
pub struct FileRow {
    id: IdModel,
    path: String,
    size: i64,
}

impl FileRow {
    pub fn into_model(self) -> FileModel {
        FileModel {
            id: self.id,
            path: PathBuf::from(self.path),
            size: u64::try_from(self.size).expect("Size should be more than zero"),
        }
    }
}

fn copy_and_hash_stream<R, W>(reader: &mut R, writer: &mut W) -> io::Result<(usize, blake3::Hash)>
where
    R: Read,
    W: Write,
{
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 8 * 1024];

    let mut size = 0;

    loop {
        let bytes_read = reader.read(&mut buf)?;
        if bytes_read == 0 {
            break;
        }
        size += bytes_read;

        let chunk = &buf[..bytes_read];
        writer.write_all(chunk)?;
        hasher.update(chunk);
    }

    Ok((size, hasher.finalize()))
}

fn prepare_hash_based_path(
    to_dir_path: &Path,
    hash: &blake3::Hash,
    extension: Option<&OsStr>,
) -> io::Result<PathBuf> {
    let mut path = to_dir_path.to_owned();

    let hash_encoded = hash.to_hex();

    path.push(&hash_encoded[..2]);
    fs::create_dir_all(&path)?;

    path.push(hash_encoded.as_str());

    if let Some(extension) = extension {
        path.set_extension(extension.to_ascii_lowercase());
    }

    Ok(path)
}

fn remove_parents_while<P, W>(path: P, predicate: W) -> io::Result<bool>
where
    P: AsRef<Path>,
    W: Fn(&Path) -> bool,
{
    let mut removed_any = false;

    let mut path = path.as_ref();
    if !path.exists() {
        return Ok(removed_any);
    }

    while predicate(path) && path.parent().is_some() {
        if path.is_dir() {
            match fs::remove_dir(path) {
                Ok(()) => removed_any = true,
                Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => break,
                Err(e) => return Err(e),
            }
        } else if path.is_file() {
            match fs::remove_file(path) {
                Ok(()) => removed_any = true,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e),
            }
        } else {
            break;
        }

        path = path
            .parent()
            .expect("Parent must exist because path.parent().is_some() == true");
    }

    Ok(removed_any)
}
