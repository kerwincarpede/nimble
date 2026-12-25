use std::borrow::Cow;
use std::path::Path;

const PROGRAMS: [&str; 4] = ["com", "exe", "bat", "cmd"];

pub(super) fn with_quoted_program<'a>(script: &'a str, extensions: &str) -> Cow<'a, str> {
    match unquoted_program(script, extensions) {
        Some(program) => format!("\"{program}\"{}", &script[program.len()..]).into(),
        None => script.into(),
    }
}

fn unquoted_program<'a>(script: &'a str, extensions: &str) -> Option<&'a str> {
    let first = script.split([' ', '\t', ',', ';', '=']).next()?;
    if first.len() == script.len()
        || !Path::new(first).is_absolute()
        || script.contains(['&', '|', '\r', '\n'])
        || runs_by_itself(first, extensions)
    {
        return None;
    }
    let mut programs = script
        .match_indices(' ')
        .map(|(end, _)| &script[..end])
        .chain([script])
        .filter(|path| is_program(path));
    let program = programs.next()?;
    programs.next().is_none().then_some(program)
}

fn runs_by_itself(path: &str, extensions: &str) -> bool {
    Path::new(path).is_file()
        || extensions
            .split(';')
            .map(|extension| extension.trim_start_matches('.'))
            .chain(PROGRAMS)
            .filter(|extension| !extension.is_empty())
            .any(|extension| Path::new(&format!("{path}.{extension}")).is_file())
}

fn is_program(path: &str) -> bool {
    !path.contains(['"', '%', '^', '<', '>'])
        && Path::new(path).extension().is_some_and(|extension| {
            PROGRAMS
                .iter()
                .any(|program| extension.eq_ignore_ascii_case(program))
        })
        && Path::new(path).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD;.VBS";

    #[test]
    fn a_program_in_a_folder_with_spaces_is_quoted_only_when_nothing_else_could_run() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        assert!(!root.contains(' '), "{root}");
        for folder in ["my tools", "other tools", "two tools"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        for file in [
            "my tools\\x.cmd",
            "my tools\\run (x86).exe",
            "my tools\\a&b.cmd",
            "my tools\\notes.txt",
            "other.vbs",
            "other tools\\x.cmd",
            "two tools\\a.cmd",
            "two tools\\a.cmd b.cmd",
        ] {
            std::fs::write(dir.path().join(file), "").unwrap();
        }
        let x = format!("{root}\\my tools\\x.cmd");
        for rest in ["", " arg", " \"a b\" c", " %OS% > out.txt"] {
            assert_eq!(
                with_quoted_program(&format!("{x}{rest}"), EXTENSIONS),
                format!("\"{x}\"{rest}")
            );
        }
        assert_eq!(
            with_quoted_program(&format!("{root}\\my tools\\run (x86).exe /q"), EXTENSIONS),
            format!("\"{root}\\my tools\\run (x86).exe\" /q")
        );
        for script in [
            format!("\"{x}\" arg"),
            format!("{x} || echo failed"),
            format!("{x} & echo next"),
            format!("{x}\necho next"),
            format!("{root}\\my tools\\a&b.cmd arg"),
            format!("{root}\\my tools\\notes.txt arg"),
            format!("{root}\\my tools\\missing.cmd arg"),
            format!("{root}\\other tools\\x.cmd arg"),
            format!("{root}\\two tools\\a.cmd b.cmd"),
            "my tools\\x.cmd arg".into(),
            "echo hi".into(),
            " echo lead".into(),
            String::new(),
        ] {
            assert_eq!(with_quoted_program(&script, EXTENSIONS), script);
        }
    }
}
