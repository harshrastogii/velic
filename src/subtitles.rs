//! Subtitle tracks: SRT, WebVTT, ASS/SSA and MicroDVD (.sub) parsing,
//! text-encoding handling, plus lookup by playback time.


#[derive(Clone, Debug)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct SubtitleTrack {
    pub name: String,
    pub cues: Vec<Cue>,
}

impl SubtitleTrack {
}

/// Picks the parser from the text itself.
pub fn parse_any(name: &str, text: &str, fps: f64) -> SubtitleTrack {
    let head: String = text.chars().take(4000).collect();
    if head.contains("[Script Info]") || head.contains("[Events]") || head.lines().any(|l| l.starts_with("Dialogue:")) {
        return parse_ass(name, text);
    }
    if head.lines().find(|l| !l.trim().is_empty()).is_some_and(|l| l.trim_start().starts_with('{') && l.contains("}{")) {
        return parse_microdvd(name, text, fps);
    }
    parse(name, text)
}

/// Text of an ASS dialogue line without override tags.
fn ass_text(t: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in t.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ").trim().to_string()
}

fn ass_time(s: &str) -> Option<f64> {
    // H:MM:SS.cc
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    Some(parts[0].parse::<f64>().ok()? * 3600.0 + parts[1].parse::<f64>().ok()? * 60.0 + parts[2].parse::<f64>().ok()?)
}

pub fn parse_ass(name: &str, text: &str) -> SubtitleTrack {
    let mut cues = Vec::new();
    let mut fields: Vec<String> = vec!["layer", "start", "end", "style", "name", "marginl", "marginr", "marginv", "effect", "text"].into_iter().map(String::from).collect();
    let mut in_events = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_events = l.eq_ignore_ascii_case("[Events]");
            continue;
        }
        if !in_events {
            continue;
        }
        if let Some(f) = l.strip_prefix("Format:") {
            fields = f.split(',').map(|x| x.trim().to_lowercase()).collect();
            continue;
        }
        let Some(rest) = l.strip_prefix("Dialogue:") else { continue };
        let parts: Vec<&str> = rest.splitn(fields.len(), ',').collect();
        let get = |k: &str| fields.iter().position(|f| f == k).and_then(|i| parts.get(i)).map(|s| s.trim());
        let (Some(a), Some(b), Some(t)) = (get("start").and_then(ass_time), get("end").and_then(ass_time), fields.iter().position(|f| f == "text").and_then(|i| parts.get(i))) else { continue };
        let body = ass_text(t);
        if !body.is_empty() {
            cues.push(Cue { start: a, end: b, text: body });
        }
    }
    cues.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    SubtitleTrack { name: name.to_string(), cues }
}

/// MicroDVD: `{start frame}{end frame}text|second line`; a first cue of
/// `{1}{1}23.976` gives the frame rate.
pub fn parse_microdvd(name: &str, text: &str, fps: f64) -> SubtitleTrack {
    let mut fps = if fps > 0.0 { fps } else { 25.0 };
    let mut cues = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        let Some(r1) = l.strip_prefix('{') else { continue };
        let Some((a, r2)) = r1.split_once('}') else { continue };
        let Some(r3) = r2.strip_prefix('{') else { continue };
        let Some((b, body)) = r3.split_once('}') else { continue };
        let (Ok(a), Ok(b)) = (a.parse::<f64>(), b.parse::<f64>()) else { continue };
        if a <= 1.0 && b <= 1.0 {
            if let Ok(f) = body.trim().parse::<f64>() {
                if f > 0.0 {
                    fps = f;
                }
                continue;
            }
        }
        let mut t = String::new();
        let mut depth = 0;
        for c in body.chars() {
            match c {
                '{' => depth += 1,
                '}' if depth > 0 => depth -= 1,
                '|' if depth == 0 => t.push('\n'),
                _ if depth == 0 => t.push(c),
                _ => {}
            }
        }
        if !t.trim().is_empty() {
            cues.push(Cue { start: a / fps, end: b / fps, text: t.trim().to_string() });
        }
    }
    SubtitleTrack { name: name.to_string(), cues }
}

/// Settings › Subtitles › Text encoding, as libmpv calls them ("+" = even if
/// the text happens to be valid UTF-8).
pub const ENCODINGS: [&str; 18] = [
    "auto", "+utf-8", "+cp1252", "+latin1", "+cp1250", "+cp1251", "+koi8-r", "+cp1253", "+cp1254", "+cp1255", "+cp1256", "+cp1257", "+cp1258", "+cp874", "+shift_jis", "+gb18030", "+big5", "+cp949",
];

/// Bytes to text: `enc` 0 = automatic (UTF-8, else Windows-1252),
/// 1 = UTF-8, 2 = Windows-1252, 3 = ISO-8859-1.
pub fn decode(bytes: &[u8], enc: usize) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    // UTF-16 with a byte-order mark
    if bytes.len() >= 2 && (bytes[..2] == [0xFF, 0xFE] || bytes[..2] == [0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        return String::from_utf16_lossy(&units);
    }
    match enc {
        1 => String::from_utf8_lossy(bytes).to_string(),
        2 => cp1252(bytes),
        3 => bytes.iter().map(|&b| b as char).collect(),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => cp1252(bytes),
        },
    }
}

fn cp1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}',
        '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
    ];
    bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }).collect()
}

pub fn parse(name: &str, text: &str) -> SubtitleTrack {
    let mut cues = Vec::new();
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        if lines.is_empty() {
            continue;
        }
        let time_line = lines.iter().position(|l| l.contains("-->"));
        let Some(ti) = time_line else { continue };
        let Some((start, end)) = parse_times(lines[ti]) else {
            continue;
        };
        let body = strip_tags(&lines[ti + 1..].join("\n"));
        if body.trim().is_empty() {
            continue;
        }
        cues.push(Cue {
            start,
            end,
            text: body.trim().to_string(),
        });
    }
    cues.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    SubtitleTrack {
        name: name.to_string(),
        cues,
    }
}

fn parse_times(line: &str) -> Option<(f64, f64)> {
    let (a, b) = line.split_once("-->")?;
    Some((parse_ts(a.trim())?, parse_ts(b.trim())?))
}

fn parse_ts(s: &str) -> Option<f64> {
    // 00:00:01,000 or 00:00:01.000 or 00:01.000
    let s = s.split_whitespace().next()?.replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.len() {
        3 => (parts[0].parse::<f64>().ok()?, parts[1].parse::<f64>().ok()?, parts[2].parse::<f64>().ok()?),
        2 => (0.0, parts[0].parse::<f64>().ok()?, parts[1].parse::<f64>().ok()?),
        _ => return None,
    };
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Removes `<i>`, `<b>`, `<font …>` and VTT voice tags.
fn strip_tags(t: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in t.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\n<i>Hello</i>\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n";
        let t = parse_any("a.srt", srt, 25.0);
        assert_eq!(t.cues.len(), 2);
        assert_eq!(t.cues[0].text, "Hello");
        let ass = "[Script Info]\nTitle: x\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,{\\b1}Hi, there\\Nfriend\n";
        let t = parse_any("a.ass", ass, 25.0);
        assert_eq!(t.cues.len(), 1);
        assert_eq!(t.cues[0].text, "Hi, there\nfriend");
        assert!((t.cues[0].start - 1.5).abs() < 1e-6);
        let sub = "{1}{1}25\n{25}{50}One|Two\n";
        let t = parse_any("a.sub", sub, 0.0);
        assert_eq!(t.cues.len(), 1);
        assert_eq!(t.cues[0].text, "One\nTwo");
        assert!((t.cues[0].start - 1.0).abs() < 1e-6);
        assert_eq!(decode(&[0x93, b'q', 0x94], 0), "\u{201C}q\u{201D}");
    }
}
