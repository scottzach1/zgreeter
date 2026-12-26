//! What the user types.

use zeroize::Zeroize as _;

/// In bytes. More than any password that PAM accepts.
const MOST: usize = 1024;

/// It stays in one place in memory and never grows, so no copies are left behind, and is
/// overwritten when it is dropped. It has no `Debug`, `Display` or `Clone` on purpose.
pub struct Secret {
    bytes: Box<[u8; MOST]>,
    length: usize,
}

impl Default for Secret {
    fn default() -> Self {
        Self {
            bytes: Box::new([0; MOST]),
            length: 0,
        }
    }
}

impl Secret {
    /// Ignores what does not fit.
    pub fn push(&mut self, letter: char) {
        let end = self.length + letter.len_utf8();
        if let Some(place) = self.bytes.get_mut(self.length..end) {
            letter.encode_utf8(place);
            self.length = end;
        }
    }

    pub fn pop(&mut self) {
        let last = self.as_str().chars().next_back().map_or(0, char::len_utf8);
        let end = self.length;
        self.length -= last;
        self.bytes[self.length..end].zeroize();
    }

    pub fn clear(&mut self) {
        self.bytes.zeroize();
        self.length = 0;
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    #[must_use]
    pub fn letters(&self) -> usize {
        self.as_str().chars().count()
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        // Only whole letters are ever added or removed.
        std::str::from_utf8(&self.bytes[..self.length]).unwrap_or_default()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_letters_are_overwritten() {
        let mut secret = Secret::default();
        for letter in "aé€".chars() {
            secret.push(letter);
        }
        assert_eq!((secret.as_str(), secret.letters()), ("aé€", 3));
        secret.pop();
        assert_eq!(secret.as_str(), "aé");
        assert!(secret.bytes[3..].iter().all(|&byte| byte == 0));
        secret.clear();
        assert!(secret.bytes.iter().all(|&byte| byte == 0));
        secret.pop();
        assert!(secret.is_empty());
    }

    #[test]
    fn it_never_grows() {
        let mut secret = Secret::default();
        let place = secret.bytes.as_ptr();
        for _ in 0..2000 {
            secret.push('€');
        }
        assert_eq!(secret.letters(), MOST / 3);
        assert_eq!(secret.bytes.as_ptr(), place);
    }
}
