//! Which files belong together: the order people expect names in ("2" before
//! "10"), the next episodes in a folder, and the subtitle file meant for a
//! video even when the two are named differently.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// Compares names the way file managers do: digits by value, letters
/// without regard to case.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let number = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) {
                        s.push(c);
                    }
                    s.trim_start_matches('0').to_string()
                };
                let (m, n) = (number(&mut x), number(&mut y));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                let o = p.to_lowercase().cmp(q.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn stem_of(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn sort_paths(v: &mut [PathBuf]) {
    v.sort_by(|a, b| natural(&name_of(a), &name_of(b)));
}

/// Edit distance between two names.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (diag + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            diag = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

/// "show.s02e07.720p" → (2, 7). Also "2x07".
fn season_episode(s: &str) -> Option<(u32, u32)> {
    let b = s.as_bytes();
    let number = |mut i: usize| {
        let from = i;
        while i < b.len() && b[i].is_ascii_digit() && i - from < 4 {
            i += 1;
        }
        (i > from).then(|| (s[from..i].parse::<u32>().unwrap_or(0), i))
    };
    for i in 0..b.len() {
        let fresh = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        if b[i] == b's' && fresh {
            if let Some((season, mut j)) = number(i + 1) {
                while j < b.len() && matches!(b[j], b' ' | b'.' | b'_' | b'-') {
                    j += 1;
                }
                if b.get(j) == Some(&b'e') {
                    if let Some((ep, _)) = number(j + 1) {
                        return Some((season, ep));
                    }
                }
            }
        }
        if b[i].is_ascii_digit() && fresh {
            if let Some((season, j)) = number(i) {
                if b.get(j) == Some(&b'x') && season < 100 {
                    if let Some((ep, k)) = number(j + 1) {
                        // not a picture size such as 1280x720
                        if k - j - 1 <= 3 && b.get(k).is_none_or(|c| !c.is_ascii_alphanumeric()) {
                            return Some((season, ep));
                        }
                    }
                }
            }
        }
    }
    None
}

/// The number that tells `name` from the other files of its series: where it
/// first differs from the most similar of `others`.
fn number_in_series(name: &str, others: &[String]) -> Option<(String, u32)> {
    let common = |o: &str| name.char_indices().zip(o.chars()).find(|((_, a), b)| a != b).map(|((i, _), _)| i).unwrap_or(name.len().min(o.len()));
    let mut at = others.iter().filter(|o| *o != name).map(|o| common(o)).max()?;
    if !name.is_char_boundary(at) {
        return None;
    }
    // back to the start of the number the two were in the middle of
    while at > 0 && name.as_bytes()[at - 1].is_ascii_digit() {
        at -= 1;
    }
    let digits: String = name[at..].chars().take_while(char::is_ascii_digit).collect();
    Some((name[..at].to_string(), digits.parse().ok()?))
}

/// The subtitle files meant for `media`, best first. `videos` are the
/// videos in its folder, `subs` the subtitle files in and just below it.
pub fn subtitles_for(media: &Path, videos: &[PathBuf], subs: &[PathBuf]) -> Vec<PathBuf> {
    let me = stem_of(media);
    if me.is_empty() || subs.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = videos.iter().map(|p| stem_of(p)).collect();
    // a file that carries another video's fuller name ("Aliens" beside "Alien") is that one's
    let subs: Vec<PathBuf> = subs.iter().filter(|s| !names.iter().any(|n| n.len() > me.len() && stem_of(s).contains(n.as_str()))).cloned().collect();
    // 1. the video's name, with anything after it (a language, "forced", …)
    let mut v: Vec<PathBuf> = subs.iter().filter(|s| stem_of(s).starts_with(&me)).cloned().collect();
    v.sort_by(|a, b| stem_of(a).len().cmp(&stem_of(b).len()).then_with(|| natural(&name_of(a), &name_of(b))));
    // … or anywhere in it
    let mut more: Vec<PathBuf> = subs.iter().filter(|s| !v.contains(s) && stem_of(s).contains(&me)).cloned().collect();
    sort_paths(&mut more);
    v.extend(more);
    if !v.is_empty() {
        return v;
    }
    // files that carry another video's name are taken
    let free: Vec<&PathBuf> = subs.iter().filter(|s| !names.iter().any(|n| !n.is_empty() && *n != me && stem_of(s).contains(n.as_str()))).collect();
    // 2. the same season and episode
    if let Some(ep) = season_episode(&me) {
        let mut hit: Vec<PathBuf> = free.iter().filter(|s| season_episode(&stem_of(s)) == Some(ep)).map(|s| s.to_path_buf()).collect();
        hit.sort_by_key(|s| distance(&stem_of(s), &me));
        return hit;
    }
    // 3. the same place in a numbered series
    if names.len() > 2 && free.len() > 1 {
        let sub_names: Vec<String> = free.iter().map(|s| stem_of(s)).collect();
        if let Some((_, n)) = number_in_series(&me, &names) {
            let mut hit: Vec<(usize, PathBuf)> = free
                .iter()
                .zip(&sub_names)
                .filter_map(|(s, sn)| number_in_series(sn, &sub_names).filter(|(_, k)| *k == n).map(|(prefix, _)| (distance(&prefix, &me), s.to_path_buf())))
                .collect();
            hit.sort_by_key(|h| h.0);
            if !hit.is_empty() {
                return hit.into_iter().map(|h| h.1).collect();
            }
        }
    }
    // 4. a video on its own with a similar name: each must be the other's closest
    if names.len() * free.len() <= 10_000 {
        let best = free.iter().map(|s| (distance(&stem_of(s), &me), *s)).min_by_key(|x| x.0);
        if let Some((d, s)) = best {
            let sn = stem_of(s);
            let mine = names.iter().filter(|n| **n != me).all(|n| distance(n, &sn) > d);
            if mine && d * 5 < (me.chars().count() + sn.chars().count()) * 2 {
                return vec![s.clone()];
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &[&str]) -> Vec<PathBuf> {
        v.iter().map(|s| Path::new("/m").join(s)).collect()
    }
    fn find(media: &str, videos: &[&str], subs: &[&str]) -> Vec<String> {
        subtitles_for(&Path::new("/m").join(media), &p(videos), &p(subs)).iter().map(|x| name_of(x)).collect()
    }

    #[test]
    fn numbers_sort_by_value() {
        let mut v = p(&["Ep 10.mkv", "ep 2.mkv", "Ep 1.mkv", "Ep 02b.mkv"]);
        sort_paths(&mut v);
        assert_eq!(v, p(&["Ep 1.mkv", "ep 2.mkv", "Ep 02b.mkv", "Ep 10.mkv"]));
        assert_eq!(natural("a", "a"), Ordering::Equal);
        assert_eq!(natural("a99999999999999999999999", "a100000000000000000000000"), Ordering::Less);
    }

    #[test]
    fn the_same_name_comes_first() {
        assert_eq!(find("Film.mkv", &["Film.mkv"], &["Film.en.forced.srt", "Film.srt", "other.srt"]), ["Film.srt", "Film.en.forced.srt"]);
        assert_eq!(find("Film.mkv", &["Film.mkv"], &["[group] Film (en).ass"]), ["[group] Film (en).ass"]);
    }

    #[test]
    fn episodes_match_across_naming() {
        let videos = ["Show.S01E01.1080p.mkv", "Show.S01E02.1080p.mkv", "Show.S01E03.1080p.mkv"];
        assert_eq!(find(videos[1], &videos, &["show - 1x01.srt", "show - 1x02.srt", "show - 1x03.srt"]), ["show - 1x02.srt"]);
        assert!(find(videos[1], &videos, &["show - 1x03.srt"]).is_empty());
        let anime = ["[A] Title - 01 [x264].mkv", "[A] Title - 02 [x264].mkv", "[A] Title - 11 [x264].mkv"];
        assert_eq!(find(anime[1], &anime, &["title_ep1.ass", "title_ep2.ass", "title_ep11.ass"]), ["title_ep2.ass"]);
        assert_eq!(find(anime[2], &anime, &["title_ep1.ass", "title_ep2.ass", "title_ep11.ass"]), ["title_ep11.ass"]);
    }

    #[test]
    fn unrelated_files_stay_out() {
        assert!(find("Holiday.mp4", &["Holiday.mp4"], &["The Godfather 1972.srt"]).is_empty());
        // that one belongs to the other film
        assert!(find("Alien.mkv", &["Alien.mkv", "Aliens 2.mkv"], &["Aliens 2.en.srt"]).is_empty());
        assert_eq!(find("The.Big.Film.2020.mkv", &["The.Big.Film.2020.mkv"], &["The Big Film (2020).srt"]), ["The Big Film (2020).srt"]);
        assert_eq!(season_episode("clip 1280x720"), None);
        assert_eq!(season_episode("héros s1.e4"), Some((1, 4)));
    }
}
