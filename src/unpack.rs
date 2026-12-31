//! Unpacking the bundled runtime.

use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

/// Unpacks the plugin's own archive into `folder`.
pub fn unpack<R: Read>(archive: &mut tar::Archive<R>, folder: &Path) -> io::Result<()> {
    archive.set_preserve_permissions(true);
    if cfg!(windows) {
        unpack_entries(archive, folder)
    } else {
        archive.unpack(folder)
    }
}

/// `Archive::unpack` asks for the canonical path of every folder it writes to,
/// which Windows refuses inside the POM sandbox (an AppContainer that may not
/// read the folders above the plugin's): "Access is denied while
/// canonicalizing". The entries are written where their names say instead; a
/// name that leaves the folder is an error.
fn unpack_entries<R: Read>(archive: &mut tar::Archive<R>, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let target = inside(folder, &entry.path()?)?;
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if kind.is_hard_link() {
            let source = entry
                .link_name()?
                .ok_or_else(|| io::Error::other("a hard link without a target"))?;
            fs::copy(inside(folder, &source)?, &target)?;
        } else {
            entry.unpack(&target)?;
        }
    }
    Ok(())
}

fn inside(folder: &Path, name: &Path) -> io::Result<PathBuf> {
    let mut path = folder.to_path_buf();
    for part in name.components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => {
                return Err(io::Error::other(format!(
                    "{} leaves the archive",
                    name.display()
                )))
            }
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(entries: &[(&str, tar::EntryType, &str)]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, kind, text) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(*kind);
            header.set_mode(0o755);
            let name = path.as_bytes();
            header.as_old_mut().name[..name.len()].copy_from_slice(name);
            let body = if *kind == tar::EntryType::Link {
                header.set_link_name(text).unwrap();
                ""
            } else {
                *text
            };
            header.set_size(body.len() as u64);
            header.set_cksum();
            builder.append(&header, body.as_bytes()).unwrap();
        }
        builder.into_inner().unwrap()
    }

    #[test]
    fn entries_land_where_their_names_say_and_never_outside() {
        use tar::EntryType::{Directory, Link, Regular};
        let root = std::env::temp_dir().join(format!("code-server-entries-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("runtime");
        let bytes = archive(&[
            ("./app/", Directory, ""),
            ("./app/a.js", Regular, "one"),
            ("deep/er/b.js", Regular, "two"),
            ("copy.js", Link, "app/a.js"),
        ]);
        unpack_entries(&mut tar::Archive::new(bytes.as_slice()), &folder).unwrap();
        let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read("app/a.js"), "one");
        assert_eq!(read("deep/er/b.js"), "two");
        assert_eq!(read("copy.js"), "one");

        let bytes = archive(&[("../out.js", Regular, "no")]);
        assert!(unpack_entries(&mut tar::Archive::new(bytes.as_slice()), &folder).is_err());
        assert!(!root.join("out.js").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
