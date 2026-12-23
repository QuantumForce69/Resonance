/// Reconnect delays in seconds: 5, 10, 20, then 30 forever until reset.
#[derive(Debug, Clone)]
pub struct Backoff {
    next: u32,
}

impl Backoff {
    pub const START: u32 = 5;
    pub const CAP: u32 = 30;

    pub fn new() -> Self {
        Self { next: Self::START }
    }

    pub fn next_delay(&mut self) -> u32 {
        let d = self.next;
        self.next = (self.next * 2).min(Self::CAP);
        d
    }

    pub fn reset(&mut self) {
        self.next = Self::START;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_to_a_cap_and_resets() {
        let mut b = Backoff::new();
        let seq: Vec<u32> = (0..5).map(|_| b.next_delay()).collect();
        assert_eq!(seq, vec![5, 10, 20, 30, 30]);
        b.reset();
        assert_eq!(b.next_delay(), 5);
    }
}
