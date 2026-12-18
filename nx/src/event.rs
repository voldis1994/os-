//! NX-EVENT — typed event headers (§09). No power/reset semantics.

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    BootStage = 1,
    KeyDown = 10,
    KeyUp = 11,
    TextInput = 12,
    Timer = 20,
    GoalSet = 30,
    MemoryMatch = 31,
    Inference = 32,
    ActionRequest = 40,
    ActionResult = 41,
    Error = 50,
    UiRefresh = 60,
    LinkChange = 70,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct EventHeader {
    pub version: u8,
    pub kind: u8,
    pub flags: u16,
    pub source_id: u32,
    pub seq: u64,
    pub monotonic_ns: u64,
    pub trace_id: u64,
    pub payload_len: u32,
    pub checksum: u32,
}

impl EventHeader {
    pub const SIZE: usize = 40;

    pub fn new(kind: EventKind, source_id: u32, seq: u64, mono_ns: u64, trace_id: u64) -> Self {
        Self {
            version: 1,
            kind: kind as u8,
            flags: 0,
            source_id,
            seq,
            monotonic_ns: mono_ns,
            trace_id,
            payload_len: 0,
            checksum: 0,
        }
    }
}

/// Bounded SPSC-ish ring for IRQ → worker handoff (kernel uses static buffer).
pub struct EventRing<const N: usize> {
    buf: [EventHeader; N],
    head: usize,
    tail: usize,
    pub dropped: u64,
}

impl<const N: usize> EventRing<N> {
    pub const fn new() -> Self {
        Self {
            buf: [EventHeader {
                version: 0,
                kind: 0,
                flags: 0,
                source_id: 0,
                seq: 0,
                monotonic_ns: 0,
                trace_id: 0,
                payload_len: 0,
                checksum: 0,
            }; N],
            head: 0,
            tail: 0,
            dropped: 0,
        }
    }

    pub fn push(&mut self, ev: EventHeader) -> bool {
        let next = (self.head + 1) % N;
        if next == self.tail {
            self.dropped += 1;
            return false;
        }
        self.buf[self.head] = ev;
        self.head = next;
        true
    }

    pub fn pop(&mut self) -> Option<EventHeader> {
        if self.tail == self.head {
            return None;
        }
        let ev = self.buf[self.tail];
        self.tail = (self.tail + 1) % N;
        Some(ev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_drop_on_overflow() {
        let mut r = EventRing::<4>::new();
        for i in 0..3 {
            assert!(r.push(EventHeader::new(EventKind::Timer, 1, i, 0, 0)));
        }
        assert!(!r.push(EventHeader::new(EventKind::Timer, 1, 99, 0, 0)));
        assert_eq!(r.dropped, 1);
        assert!(r.pop().is_some());
    }
}
