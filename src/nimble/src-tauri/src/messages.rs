use std::io::Write;

pub(crate) fn write_line(mut to: impl Write, message: std::fmt::Arguments) {
    let _ = to.write_all(format!("{message}\n").as_bytes());
}

macro_rules! eprintln {
    () => {
        $crate::messages::write_line(std::io::stderr(), format_args!(""))
    };
    ($($message:tt)*) => {
        $crate::messages::write_line(std::io::stderr(), format_args!($($message)*))
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_message_compiles() {
        eprintln!();
    }
}
