/// Reads the variable-length values of the database one after the other.
pub struct Cursor<'a>(pub &'a [u8]);

impl<'a> Cursor<'a> {
    pub fn take(&mut self, length: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }

    pub fn byte(&mut self) -> u8 {
        self.take(1)[0]
    }

    pub fn number(&mut self) -> u32 {
        if let [byte @ ..0x80, rest @ ..] = self.0 {
            self.0 = rest;
            return u32::from(*byte);
        }
        let mut value = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.byte();
            value |= u32::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                break;
            }
        }
        value
    }

    /// How many items follow. Each takes at least a byte, so a damaged count cannot ask
    /// for more memory than there is.
    fn count(&mut self) -> usize {
        let count = self.number() as usize;
        assert!(count <= self.0.len(), "more items than bytes");
        count
    }

    pub fn numbers_into(&mut self, numbers: &mut Vec<u32>) {
        let count = self.count();
        numbers.extend((0..count).map(|_| self.number()));
    }

    pub fn numbers(&mut self) -> Vec<u32> {
        let mut numbers = Vec::new();
        self.numbers_into(&mut numbers);
        numbers
    }

    pub fn skip_numbers(&mut self) {
        for _ in 0..self.number() {
            self.number();
        }
    }

    pub fn bytes(&mut self) -> &'a [u8] {
        let length = self.number() as usize;
        self.take(length)
    }

    pub fn text(&mut self) -> &'a str {
        std::str::from_utf8(self.bytes()).unwrap_or_default()
    }

    pub fn texts(&mut self) -> Vec<String> {
        let count = self.count();
        (0..count).map(|_| self.text().to_string()).collect()
    }

    pub fn pairs(&mut self) -> Vec<(String, String)> {
        let count = self.count();
        let pair = |_| (self.text().to_string(), self.text().to_string());
        (0..count).map(pair).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "more items than bytes")]
    fn damaged_counts_do_not_reserve_memory() {
        Cursor(&[0xff, 0xff, 0xff, 0xff, 0x0f, 1]).pairs();
    }
}
