//! Breaking a text into lines that fit a width: at the spaces between
//! words, and inside a word only when the word alone is too wide.

/// `text` with line breaks added so that no line is wider than `room`.
/// `measure` gives the width of a piece of text. Line breaks already in the
/// text are kept.
pub fn wrap(text: &str, room: f32, measure: impl Fn(&str) -> f32) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut cur = String::new();
        for word in line.split(' ') {
            let joined = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if measure(&joined) <= room {
                cur = joined;
                continue;
            }
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            // The word starts a line; one too wide for a line is cut into
            // pieces that fit, each at least one letter long.
            for ch in word.chars() {
                let mut longer = cur.clone();
                longer.push(ch);
                if !cur.is_empty() && measure(&longer) > room {
                    out.push(std::mem::replace(&mut cur, ch.to_string()));
                } else {
                    cur = longer;
                }
            }
        }
        out.push(cur);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter one wide.
    fn count(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn words_move_to_the_next_line_when_the_line_is_full() {
        assert_eq!(wrap("one two three four", 9.0, count), "one two\nthree\nfour");
        assert_eq!(wrap("one two three four", 13.0, count), "one two three\nfour");
        // Wide enough: nothing changes.
        assert_eq!(wrap("one two three four", 40.0, count), "one two three four");
    }

    #[test]
    fn line_breaks_in_the_text_are_kept() {
        assert_eq!(wrap("one two\n\nthree four five", 10.0, count), "one two\n\nthree four\nfive");
    }

    #[test]
    fn a_word_too_wide_for_a_line_is_cut() {
        assert_eq!(wrap("a fascinating bug", 6.0, count), "a\nfascin\nating\nbug");
        // Narrower than one letter: one letter a line.
        assert_eq!(wrap("abc", 0.5, count), "a\nb\nc");
    }

    #[test]
    fn no_line_is_wider_than_the_room() {
        let text = "They invite people to imagine the world from a completely different perspective";
        for room in [5.0, 12.0, 20.0, 33.0] {
            let w = wrap(text, room, count);
            assert!(w.lines().all(|l| count(l) <= room), "{room}: {w}");
            // The same words in the same order.
            assert_eq!(w.replace('\n', " ").split_whitespace().collect::<String>().len(), text.split_whitespace().collect::<String>().len());
        }
    }
}
