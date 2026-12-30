
pub fn out(all: &[(String, bool)]) -> Option<bool> {
    (!all.is_empty()).then(|| all.iter().all(|x| x.1))
}

#[derive(Default)]
pub struct Hush(Vec<String>);
impl Hush {
    pub fn set(&mut self, all: &[(String, bool)], quiet: bool) -> Vec<String> {
        let other: Vec<String> = all.iter().filter(|x| x.1 != quiet).map(|x| x.0.clone()).collect();
        if quiet {
            self.0.extend(other.iter().cloned());
            return other;
        }
        let ours = std::mem::take(&mut self.0);
        let back: Vec<String> = other.iter().filter(|x| ours.contains(x)).cloned().collect();
        if back.is_empty() {
            other
        } else {
            back
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        v.iter().map(|(n, m)| (n.to_string(), *m)).collect()
    }
    #[test]
    fn quiet_only_when_none_is_left() {
        assert_eq!(out(&[]), None);
        assert_eq!(out(&all(&[("a", true), ("b", false)])), Some(false));
        assert_eq!(out(&all(&[("a", true), ("b", true)])), Some(true));
    }
    #[test]
    fn what_was_out_before_stays_so() {
        let mut h = Hush::default();
        assert_eq!(h.set(&all(&[("a", false), ("b", true)]), true), ["a"]);
        assert_eq!(h.set(&all(&[("a", true), ("b", true), ("c", false)]), true), ["c"]);
        assert_eq!(h.set(&all(&[("a", true), ("b", true), ("c", true)]), false), ["a", "c"]);
        assert_eq!(h.set(&all(&[("a", true), ("b", true)]), false), ["a", "b"], "by somebody else");
    }
}
