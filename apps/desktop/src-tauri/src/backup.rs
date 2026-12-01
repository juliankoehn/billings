use billings_core::Core;
use std::path::Path;

pub fn daily(
    core: &Core,
    today: chrono::NaiveDate,
    keep: usize,
) -> billings_core::error::Result<()> {
    let dir = core.data_dir().join("backups");
    let target = dir.join(format!("billings-{today}.sqlite3"));
    if !target.exists() {
        core.backup_to(&target)?;
    }
    rotate(&dir, keep)?;
    Ok(())
}

pub fn rotate(backups: &Path, keep: usize) -> std::io::Result<()> {
    let mut files: Vec<_> = std::fs::read_dir(backups)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("billings-") && n.ends_with(".sqlite3"))
        .collect();
    files.sort();
    let excess = files.len().saturating_sub(keep);
    for name in &files[..excess] {
        std::fs::remove_file(backups.join(name))?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_14_newest() {
        let dir = tempfile::tempdir().unwrap();
        for day in 1..=16 {
            std::fs::write(
                dir.path()
                    .join(format!("billings-2026-11-{day:02}.sqlite3")),
                b"x",
            )
            .unwrap();
        }
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
        rotate(dir.path(), 14).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left.len(), 15);
        assert!(!left.contains(&"billings-2026-11-01.sqlite3".to_string()));
        assert!(!left.contains(&"billings-2026-11-02.sqlite3".to_string()));
        assert!(left.contains(&"billings-2026-11-03.sqlite3".to_string()));
        assert!(left.contains(&"notes.txt".to_string()));
    }
}
