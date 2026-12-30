
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preedit {
    pub text: String,
    pub cursor: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
    pub preedit: Option<Preedit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{200c}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{fe20}'..='\u{fe2f}')
}
fn joined(c: &[char], i: usize) -> bool {
    if i == 0 || i >= c.len() {
        return false;
    }
    let picture = |c: char| matches!(c, '\u{2190}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}');
    let flag = |c: &char| matches!(c, '\u{1f1e6}'..='\u{1f1ff}');
    match c[i] {
        '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{20d0}'..='\u{20ff}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}' => true,
        n if is_accent(n) => true,
        n if c[i - 1] == '\u{200d}' => picture(n),
        n => flag(&n) && c[..i].iter().rev().take_while(|c| flag(c)).count() % 2 == 1,
    }
}

impl TextBox {
    pub fn new(text: &str) -> Self {
        let n = text.chars().count();
        Self { text: text.into(), caret: n, anchor: n, preedit: None }
    }
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    pub fn composing(&self) -> bool {
        self.preedit.as_ref().is_some_and(|p| !p.text.is_empty())
    }
    pub fn set(&mut self, text: &str) {
        *self = Self::new(text);
    }
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.text.chars().skip(a).take(b - a).collect()
    }
    pub fn before(&self, at: usize) -> String {
        self.text.chars().take(at).collect()
    }
    pub fn display_text(&self) -> String {
        let Some(p) = self.preedit.as_ref().filter(|p| !p.text.is_empty()) else {
            return self.text.clone();
        };
        let (a, b) = self.selection();
        let tail: String = self.text.chars().skip(b).collect();
        self.before(a) + &p.text + &tail
    }
    pub fn display_caret(&self) -> usize {
        match self.preedit.as_ref().filter(|p| !p.text.is_empty()) {
            Some(p) => self.selection().0 + p.cursor.min(p.text.chars().count()),
            None => self.caret,
        }
    }
    pub fn preedit_range(&self) -> Option<(usize, usize)> {
        let p = self.preedit.as_ref().filter(|p| !p.text.is_empty())?;
        let a = self.selection().0;
        Some((a, a + p.text.chars().count()))
    }
    fn clean_line(s: &str) -> String {
        s.trim_end_matches(['\r', '\n']).replace("\r\n", " ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
    }
    pub fn set_preedit(&mut self, s: &str, cursor: usize) {
        let clean = Self::clean_line(s);
        if clean.is_empty() {
            self.preedit = None;
            return;
        }
        let n = clean.chars().count();
        self.preedit = Some(Preedit { text: clean, cursor: cursor.min(n) });
    }
    pub fn commit_preedit(&mut self, s: &str) {
        self.preedit = None;
        if !s.is_empty() {
            self.insert(s);
        }
    }
    pub fn end_preedit(&mut self) {
        self.preedit = None;
    }
    fn replace(&mut self, a: usize, b: usize, with: &str) {
        let tail: String = self.text.chars().skip(b).collect();
        self.text = self.before(a) + with + &tail;
        self.caret = a + with.chars().count();
        self.anchor = self.caret;
        self.preedit = None;
    }
    pub fn insert(&mut self, s: &str) {
        let clean = Self::clean_line(s);
        let (a, b) = self.selection();
        const MOST: usize = 2000;
        let clean: String = clean.chars().take(MOST.saturating_sub(self.len() - (b - a))).collect();
        self.replace(a, b, &clean);
    }
    pub fn insert_lines(&mut self, s: &str) {
        let (a, b) = self.selection();
        let room = crate::desk::TEXT_MOST.saturating_sub(self.len() - (b - a));
        let clean: String = crate::desk::clean(s).chars().take(room).collect();
        self.replace(a, b, &clean);
    }
    fn to(&self, m: Move) -> usize {
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        match m {
            Move::Left => (0..i).rev().find(|&i| !joined(&c, i)).unwrap_or(0),
            Move::Right => (i + 1..c.len()).find(|&i| !joined(&c, i)).unwrap_or(c.len()),
            Move::Start => 0,
            Move::End => c.len(),
            Move::WordLeft => {
                while i > 0 && c[i - 1].is_whitespace() {
                    i -= 1;
                }
                while i > 0 && !c[i - 1].is_whitespace() {
                    i -= 1;
                }
                i
            }
            Move::WordRight => {
                while i < c.len() && !c[i].is_whitespace() {
                    i += 1;
                }
                while i < c.len() && c[i].is_whitespace() {
                    i += 1;
                }
                i
            }
        }
    }
    pub fn go(&mut self, m: Move, select: bool) {
        self.preedit = None;
        let (a, b) = self.selection();
        self.caret = match m {
            Move::Left if !select && a != b => a,
            Move::Right if !select && a != b => b,
            _ => self.to(m),
        };
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn place(&mut self, at: usize, select: bool) {
        self.preedit = None;
        self.caret = at.min(self.len());
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select_all(&mut self) {
        self.preedit = None;
        (self.anchor, self.caret) = (0, self.len());
    }
    pub fn delete(&mut self, m: Move) {
        self.preedit = None;
        let (a, b) = self.selection();
        if a != b {
            return self.replace(a, b, "");
        }
        let t = match m {
            Move::Left if self.text.chars().nth(self.caret.wrapping_sub(1)).is_some_and(is_accent) => self.caret - 1,
            _ => self.to(m),
        };
        self.replace(t.min(self.caret), t.max(self.caret), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_and_deleting_polish() {
        let mut t = TextBox::default();
        for s in ["ż", "ó", "ł", "w", "\n"] {
            t.insert(s);
        }
        assert_eq!((t.text.as_str(), t.caret), ("żółw", 4));
        t.delete(Move::Left);
        t.go(Move::Start, false);
        t.delete(Move::Right);
        assert_eq!((t.text.as_str(), t.caret), ("ół", 0));
    }
    #[test]
    fn selections() {
        let mut t = TextBox::new("one two three");
        t.go(Move::WordLeft, true);
        assert_eq!(t.selected(), "three");
        t.insert("3");
        assert_eq!(t.text, "one two 3");
        t.select_all();
        t.go(Move::Left, false);
        assert_eq!((t.caret, t.selected().as_str()), (0, ""));
        t.go(Move::WordRight, false);
        assert_eq!(t.caret, 4);
        t.delete(Move::WordRight);
        assert_eq!(t.text, "one 3");
        t.insert("a\r\nb");
        assert_eq!(t.text, "one a b3");
    }
    #[test]
    fn a_note_has_lines() {
        let mut t = TextBox::new("ab");
        t.go(Move::Left, false);
        t.insert_lines("1\r\n2");
        assert_eq!((t.text.as_str(), t.caret), ("a1\n2b", 4));
        t.insert_lines(&"x".repeat(5000));
        assert_eq!(t.len(), crate::desk::TEXT_MOST);
    }
    #[test]
    fn an_emoji_is_one_sign() {
        for sign in ["❤️", "👍🏽", "👨‍👩‍👧", "🏳️‍🌈", "🇧🇩", "1️⃣", "🏴󠁧󠁢󠁳󠁣󠁴󠁿", "😀"] {
            let n = sign.chars().count();
            let mut t = TextBox::new(&format!("a{sign}b"));
            t.go(Move::Left, false);
            t.go(Move::Left, false);
            assert_eq!(t.caret, 1, "{sign}");
            t.go(Move::Right, true);
            assert_eq!((t.caret, t.selected().as_str()), (1 + n, sign));
            t.place(1 + n, false);
            t.delete(Move::Left);
            assert_eq!((t.text.as_str(), t.caret), ("ab", 1), "{sign}");
            t.insert(sign);
            t.place(1, false);
            t.delete(Move::Right);
            assert_eq!((t.text.as_str(), t.caret), ("ab", 1), "{sign}");
        }
    }
    #[test]
    fn signs_next_to_each_other_stay_apart() {
        for (text, left) in [("🇧🇩🇵🇱", "🇧🇩"), ("🇧🇩🇵🇱🇩🇪", "🇧🇩🇵🇱"), ("👍🏽👍🏽", "👍🏽"), ("👍❤️", "👍"), ("11", "1"), ("a🇧🇩", "a")]
        {
            let mut t = TextBox::new(text);
            t.delete(Move::Left);
            assert_eq!(t.text, left, "{text}");
        }
        let mut t = TextBox::new("क्\u{200d}ष");
        t.delete(Move::Left);
        assert_eq!(t.text, "क्\u{200d}");
    }
    #[test]
    fn accents_behind_their_letter() {
        let mut t = TextBox::new("cafe\u{301}s");
        t.go(Move::Left, false);
        t.go(Move::Left, false);
        assert_eq!(t.caret, 3);
        t.go(Move::Right, false);
        assert_eq!(t.caret, 5);
        t.delete(Move::Left);
        assert_eq!((t.text.as_str(), t.caret), ("cafes", 4));
        t.place(0, false);
        t.delete(Move::Left);
        assert_eq!((t.text.as_str(), t.caret), ("cafes", 0));
        let mut t = TextBox::new("می\u{200c}روم");
        t.place(1, false);
        t.go(Move::Right, false);
        assert_eq!(t.caret, 3, "it is passed with the letter in front of it");
        t.delete(Move::Left);
        assert_eq!(t.text, "میروم");
    }
    #[test]
    fn ime_composition_and_commit() {
        let mut t = TextBox::new("明天看牙");
        t.place(2, false);
        t.set_preedit("xia'wu", 6);
        assert!(t.composing());
        assert_eq!(t.text, "明天看牙");
        assert_eq!(t.display_text(), "明天xia'wu看牙");
        assert_eq!(t.display_caret(), 8);
        assert_eq!(t.preedit_range(), Some((2, 8)));

        t.commit_preedit("下午");
        assert!(!t.composing());
        assert_eq!(t.text, "明天下午看牙");
        assert_eq!(t.display_text(), "明天下午看牙");
        assert_eq!(t.caret, 4);
        assert_eq!(t.preedit_range(), None);
    }
    #[test]
    fn ime_replaces_selection_only_on_commit() {
        let mut t = TextBox::new("hello world");
        t.go(Move::WordLeft, true);
        t.set_preedit("shi'jie", 3);
        assert_eq!(t.display_text(), "hello shi'jie");
        assert_eq!(t.display_caret(), 9);
        assert_eq!(t.preedit_range(), Some((6, 13)));
        t.end_preedit();
        assert!(!t.composing());
        assert_eq!((t.display_text().as_str(), t.selected().as_str()), ("hello world", "world"));
        t.set_preedit("", 0);
        assert!(!t.composing());
        t.set_preedit("shi'jie", 7);
        t.commit_preedit("世界");
        assert_eq!((t.text.as_str(), t.caret, t.selected().as_str()), ("hello 世界", 8, ""));
    }
}
