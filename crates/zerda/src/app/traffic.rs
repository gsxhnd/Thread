use std::collections::VecDeque;
use zerda_proxy::{Capture, Entry};

#[derive(Default)]
pub struct Traffic {
    pub proxy: Capture,
    pub search: String,
    pub selected: Option<usize>,
    pub entries: VecDeque<Entry>,
}

impl Traffic {
    pub fn active(&self) -> bool {
        self.proxy.active()
    }
    pub fn drain(&mut self) {
        for entry in self.proxy.drain() {
            if self.entries.len() == 200 {
                self.entries.pop_front();
                self.selected = self.selected.and_then(|i| i.checked_sub(1));
            }
            self.entries.push_back(entry);
        }
    }
}
