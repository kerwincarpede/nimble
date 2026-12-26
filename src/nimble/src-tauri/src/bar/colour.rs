use crate::manager::desk_config::is_hex_color;

pub(super) fn solid_hex(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    if is_hex_color(&text) {
        return Some(text);
    }
    if let Some(digits) = text.strip_prefix('#') {
        return short_hex(digits);
    }
    let (name, rest) = text.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let inner = inner.split_once('/').map_or(inner, |(colour, _)| colour);
    let parts: Vec<&str> = inner
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .collect();
    let (&[first, second, third] | &[first, second, third, _]) = parts.as_slice() else {
        return None;
    };
    let channels = match name {
        "rgb" | "rgba" => [
            amount(first, 255.0)? / 255.0,
            amount(second, 255.0)? / 255.0,
            amount(third, 255.0)? / 255.0,
        ],
        "hsl" | "hsla" => hsl(
            degrees(first)?,
            share(second)?.clamp(0.0, 1.0),
            share(third)?.clamp(0.0, 1.0),
        ),
        "oklab" => oklab(
            amount(first, 1.0)?.clamp(0.0, 1.0),
            amount(second, 0.4)?,
            amount(third, 0.4)?,
        ),
        "oklch" => {
            let chroma = amount(second, 0.4)?.max(0.0);
            let (sin, cos) = degrees(third)?.to_radians().sin_cos();
            oklab(
                amount(first, 1.0)?.clamp(0.0, 1.0),
                chroma * cos,
                chroma * sin,
            )
        }
        _ => return None,
    };
    let [red, green, blue] =
        channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}

fn short_hex(digits: &str) -> Option<String> {
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        3 | 4 => Some(
            std::iter::once('#')
                .chain(digits.chars().take(3).flat_map(|digit| [digit, digit]))
                .collect(),
        ),
        8 => Some(format!("#{}", &digits[..6])),
        _ => None,
    }
}

fn number(text: &str) -> Option<f64> {
    if text == "none" {
        return Some(0.0);
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn amount(text: &str, whole: f64) -> Option<f64> {
    match text.strip_suffix('%') {
        Some(percent) => Some(number(percent)? / 100.0 * whole),
        None => number(text),
    }
}

fn share(text: &str) -> Option<f64> {
    Some(number(text.strip_suffix('%').unwrap_or(text))? / 100.0)
}

fn degrees(text: &str) -> Option<f64> {
    [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ]
    .into_iter()
    .find_map(|(unit, scale)| Some((text.strip_suffix(unit)?, scale)))
    .map_or_else(
        || number(text),
        |(value, scale)| Some(number(value)? * scale),
    )
}

fn hsl(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
    let reach = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|offset| {
        let step = (offset + hue / 30.0).rem_euclid(12.0);
        lightness - reach * (step - 3.0).min(9.0 - step).clamp(-1.0, 1.0)
    })
}

fn oklab(lightness: f64, a: f64, b: f64) -> [f64; 3] {
    let long = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let medium = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let short = (lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short,
        -1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short,
        -0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701 * short,
    ]
    .map(|linear| {
        if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_write_a_theme_colour_gives_the_same_solid_colour() {
        for (written, solid) in [
            ("#FFB000", "#ffb000"),
            ("#fb0", "#ffbb00"),
            ("#fb08", "#ffbb00"),
            ("#ffb00080", "#ffb000"),
            ("rgb(255 176 0)", "#ffb000"),
            (" rgba(255, 176, 0, 0.5) ", "#ffb000"),
            ("rgb(100% 0% 50% / 90%)", "#ff0080"),
            ("hsl(120 100% 25%)", "#008000"),
            ("hsla(-240deg, 100%, 50%, 1)", "#00ff00"),
            ("hsl(0.5turn 100% 50%)", "#00ffff"),
            ("oklab(0.627955 0.224863 0.125846)", "#ff0000"),
            ("oklch(62.7955% 0.257683 29.2339)", "#ff0000"),
            ("oklch(1 none none)", "#ffffff"),
        ] {
            assert_eq!(solid_hex(written).as_deref(), Some(solid), "{written}");
        }
        for written in [
            "",
            "red",
            "#ffb00",
            "#gggggg",
            "#ééé",
            "rgb()",
            "rgb(1 2)",
            "rgb(1 2 x)",
            "rgb(1 2 3",
            "hsl(1px 2% 3%)",
            "lab(50% 1 1)",
        ] {
            assert_eq!(solid_hex(written), None, "{written}");
        }
    }
}
