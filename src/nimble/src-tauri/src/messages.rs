use std::io::Write;

pub(crate) fn write_line(mut to: impl Write, message: std::fmt::Arguments) {
    let _ = to.write_all(format!("{message}\n").as_bytes());
}

macro_rules! eprintln {
    ($($message:tt)*) => {
        $crate::messages::write_line(std::io::stderr(), format_args!($($message)*))
    };
}
