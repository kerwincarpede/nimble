fn is_folder(entry: &str, folder: &str) -> bool {
    let plain = |text: &str| {
        text.trim()
            .trim_matches('"')
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    plain(entry) == plain(folder)
}

pub(super) fn add(path: &str, folder: &str) -> Option<String> {
    if path.split(';').any(|entry| is_folder(entry, folder)) {
        return None;
    }
    let separator = if path.is_empty() || path.ends_with(';') {
        ""
    } else {
        ";"
    };
    Some(format!("{path}{separator}{folder}"))
}

pub(super) fn remove(path: &str, folder: &str) -> Option<String> {
    let kept: Vec<&str> = path
        .split(';')
        .filter(|entry| !is_folder(entry, folder))
        .collect();
    (kept.len() != path.split(';').count()).then(|| kept.join(";"))
}

pub(super) fn installed(folder: &str, added: bool) -> String {
    if added {
        format!("Added {folder} to your PATH. Open a new terminal to use nimble.")
    } else {
        format!("{folder} is already on your PATH.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"C:\Users\me\AppData\Local\Nimble";

    #[test]
    fn adding_and_removing_leaves_other_entries_alone() {
        for other in [
            "",
            r"%USERPROFILE%\bin",
            r#"C:\Tools;;"C:\A b\";%USERPROFILE%\bin"#,
        ] {
            let added = add(other, FOLDER).unwrap();
            assert!(added.ends_with(FOLDER));
            assert_eq!(add(&added, FOLDER), None);
            assert_eq!(remove(&added, FOLDER).unwrap_or_default(), other);
        }
        assert_eq!(remove(r"C:\Tools;C:\Nimble2", r"C:\Nimble"), None);
    }

    #[test]
    fn installing_says_whether_the_folder_was_added() {
        assert_eq!(
            installed(FOLDER, true),
            format!("Added {FOLDER} to your PATH. Open a new terminal to use nimble.")
        );
        assert_eq!(
            installed(FOLDER, false),
            format!("{FOLDER} is already on your PATH.")
        );
    }

    #[test]
    fn the_folder_is_recognised_in_any_case_with_quotes_or_a_trailing_slash() {
        let path = r#"C:\Tools;"c:\users\ME\appdata\local\nimble\";D:\Bin"#;
        assert_eq!(add(path, FOLDER), None);
        assert_eq!(remove(path, FOLDER).as_deref(), Some(r"C:\Tools;D:\Bin"));
    }
}
