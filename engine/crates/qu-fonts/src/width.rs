//! How wide a character is when nothing has measured it, and where a line of
//! text may be broken.

use unicode_width::UnicodeWidthChar;

/// Columns a character takes in a window with fixed columns: 2 for a Chinese,
/// Japanese or Korean one, 0 for a mark that sits on the letter before it.
pub fn columns(c: char) -> usize {
    c.width().unwrap_or(0)
}

/// Columns of a text.
pub fn text_columns(s: &str) -> usize {
    s.chars().map(columns).sum()
}

/// The width of a letter in em, before a font is known: what the letters of a
/// script take on average in a sentence, measured with the fonts of Windows
/// (Segoe UI, Nirmala UI, Leelawadee UI, Ebrima), and a little more, so that a
/// box is rather too wide than too narrow. `None` for a Latin or Greek letter
/// and for a sign.
pub fn of_an_em(c: char) -> Option<f64> {
    if (c as u32) < 0x300 {
        return None;
    }
    match columns(c) {
        0 => return Some(0.0),
        2 => return Some(1.0),
        _ => {}
    }
    Some(match c as u32 {
        0x400..=0x58F => 0.62,
        0x590..=0x5FF | 0xFB1D..=0xFB4F => 0.55,
        // the joined letters of Arabic and Syriac
        0x600..=0x7BF | 0x860..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => 0.5,
        0x7C0..=0x85F => 0.67,
        0x900..=0xB7F => 0.6,
        0xB80..=0xBFF => 0.82,
        0xC00..=0xCFF => 0.73,
        0xD00..=0xDFF => 0.9,
        0xE00..=0xE7F => 0.53,
        0xE80..=0xEFF => 0.62,
        0xF00..=0xFFF => 0.4,
        0x1000..=0x109F => 0.8,
        0x10A0..=0x10FF => 0.65,
        0x1200..=0x17FF => 0.7,
        _ => return None,
    })
}

/// A character of a script that is written without spaces between its words.
fn runs_on(c: char) -> bool {
    matches!(c as u32,
        0x2E80..=0x312F | 0x3190..=0x31FF | 0x3200..=0xA4CF | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// May not begin a line.
const NOT_FIRST: &str = "、。，．・：；？！゛゜ヽヾゝゞ々〻ー’”）〕］｝〉》」』】〙〗〟｠»°′″℃％‰¢‼⁇⁈⁉…‥～〜\
    ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ｡､･ﾞﾟ｣ｧｨｩｪｫｬｭｮｯｰ)]},.:;?!%";
/// May not end a line.
const NOT_LAST: &str = "‘“（〔［｛〈《「『【〘〖〝｟«｢￥＄￡([{$£¥#";

/// Whether a line may be broken between two characters that have no space
/// between them, as in Chinese and Japanese.
pub fn breaks_between(before: char, after: char) -> bool {
    (runs_on(before) || runs_on(after))
        && columns(after) > 0
        && !NOT_FIRST.contains(after)
        && !NOT_LAST.contains(before)
}

/// The parts of a word between which a line may be broken. One part for a
/// word of Latin letters.
pub fn parts(word: &str) -> Vec<&str> {
    let mut all = Vec::new();
    let (mut start, mut last) = (0, None);
    for (at, c) in word.char_indices() {
        if last.is_some_and(|l| breaks_between(l, c)) {
            all.push(&word[start..at]);
            start = at;
        }
        // a mark belongs to its letter
        if columns(c) > 0 || last.is_none() {
            last = Some(c);
        }
    }
    all.push(&word[start..]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chinese_word_has_many_places_to_break_and_a_latin_one_none() {
        assert_eq!(parts("时间序列"), ["时", "间", "序", "列"]);
        assert_eq!(parts("resistance"), ["resistance"]);
        assert_eq!(parts("电阻R=5Ω的"), ["电", "阻", "R=5Ω", "的"]);
        assert_eq!(parts(""), [""]);
    }

    #[test]
    fn marks_and_small_kana_stay_with_what_they_belong_to() {
        // no line begins with a full stop, a closing bracket or a small kana
        assert_eq!(parts("測定。「終」ちょっと"), ["測", "定。", "「終」", "ちょっ", "と"]);
        // か and a separate voice mark
        assert_eq!(parts("か\u{3099}あ"), ["か\u{3099}", "あ"]);
    }

    #[test]
    fn columns_of_scripts() {
        assert_eq!(text_columns("abc"), 3);
        assert_eq!(text_columns("电压"), 4);
        assert_eq!(text_columns("e\u{301}"), 1);
        assert_eq!(of_an_em('a'), None);
        assert_eq!(of_an_em('电'), Some(1.0));
        assert_eq!(of_an_em('\u{64E}'), Some(0.0));
        assert!(of_an_em('ש') < of_an_em('я') && of_an_em('я') < of_an_em('ம'));
        assert_eq!(of_an_em('Ω'), None);
    }
}
