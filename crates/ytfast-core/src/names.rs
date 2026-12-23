//! Names compared between services and between a song's versions: in
//! letters and digits only, and a title without what one version adds.

/// A name in letters and digits only, in small letters ("Mrs. GREEN
/// APPLE" and "Mrs. Green Apple" are one), for comparing names between
/// services. Any script's letters count.
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The first of a row's artists ("YOASOBI" of "YOASOBI, Ayase").
fn first_artist(artists: &str) -> &str {
    artists.split([',', '&']).next().unwrap_or_default().trim()
}

/// A song's title and first artist as one key: the title without what
/// one service adds and another does not ("(feat. ...)", "[Remastered]",
/// "- Single Version").
pub fn song_key(title: &str, artist: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0usize;
    for c in title.chars() {
        match c {
            '(' | '[' | '（' | '【' => depth += 1,
            ')' | ']' | '）' | '】' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.split(" - ").next().unwrap_or_default();
    format!("{}|{}", name_key(plain), name_key(first_artist(artist)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_songs_compare_across_services() {
        assert_eq!(name_key("Mrs. GREEN APPLE"), name_key("Mrs. Green Apple"));
        assert_eq!(name_key("ヨルシカ"), "ヨルシカ");
        assert_ne!(name_key("Eve"), name_key("Evee"));
        assert_eq!(
            song_key("Hikoutei", "King Gnu"),
            song_key(
                "Hikoutei (feat. Someone) - Single Version",
                "King Gnu, Other"
            )
        );
        assert_eq!(
            song_key("Bling‐Bang‐Bang‐Born", "Creepy Nuts"),
            song_key("Bling-Bang-Bang-Born", "Creepy Nuts")
        );
    }
}
