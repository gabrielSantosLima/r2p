//! Splits an H.264 Annex B byte stream into access units.

/// One emitted H.264 access unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnit {
    pub keyframe: bool,
    pub data: Vec<u8>,
}

/// Incremental Annex B access-unit assembler.
#[derive(Debug, Default)]
pub struct AnnexBUnits {
    pending: Vec<u8>,
    current: Vec<u8>,
    has_vcl: bool,
    has_key: bool,
}

impl AnnexBUnits {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8], emit: &mut impl FnMut(AccessUnit)) {
        self.pending.extend_from_slice(bytes);
        let starts = start_codes(&self.pending);
        if starts.len() < 2 {
            return;
        }
        for index in 0..starts.len() - 1 {
            let start = starts[index].0;
            let end = starts[index + 1].0;
            let nal = self.pending[start..end].to_vec();
            self.feed_nal(&nal, emit);
        }
        let keep_from = starts[starts.len() - 1].0;
        self.pending.drain(..keep_from);
    }

    pub fn flush(&mut self, emit: &mut impl FnMut(AccessUnit)) {
        if !self.pending.is_empty() {
            let nal = std::mem::take(&mut self.pending);
            self.feed_nal(&nal, emit);
        }
        self.emit_current(emit);
    }

    fn feed_nal(&mut self, nal: &[u8], emit: &mut impl FnMut(AccessUnit)) {
        let Some(nal_type) = nal_type(nal) else {
            return;
        };

        if nal_type == 9 {
            self.emit_current(emit);
        } else if (nal_type == 1 || nal_type == 5) && self.has_vcl {
            self.emit_current(emit);
        }

        self.current.extend_from_slice(nal);
        if nal_type == 1 || nal_type == 5 {
            self.has_vcl = true;
        }
        if nal_type == 5 || nal_type == 7 {
            self.has_key = true;
        }
    }

    fn emit_current(&mut self, emit: &mut impl FnMut(AccessUnit)) {
        if !self.has_vcl || self.current.is_empty() {
            self.current.clear();
            self.has_vcl = false;
            self.has_key = false;
            return;
        }
        emit(AccessUnit {
            keyframe: self.has_key,
            data: std::mem::take(&mut self.current),
        });
        self.has_vcl = false;
        self.has_key = false;
    }
}

fn nal_type(nal: &[u8]) -> Option<u8> {
    if nal.len() >= 4 && nal[0] == 0 && nal[1] == 0 && nal[2] == 0 && nal[3] == 1 {
        nal.get(4).map(|byte| byte & 0x1f)
    } else if nal.len() >= 3 && nal[0] == 0 && nal[1] == 0 && nal[2] == 1 {
        nal.get(3).map(|byte| byte & 0x1f)
    } else {
        None
    }
}

fn start_codes(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut starts = Vec::new();
    let mut pos = 0usize;
    while pos + 3 <= bytes.len() {
        if bytes[pos] == 0 && bytes[pos + 1] == 0 {
            if bytes[pos + 2] == 1 {
                starts.push((pos, 3));
                pos += 3;
                continue;
            }
            if pos + 4 <= bytes.len() && bytes[pos + 2] == 0 && bytes[pos + 3] == 1 {
                starts.push((pos, 4));
                pos += 4;
                continue;
            }
        }
        pos += 1;
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nal(nal_type: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0, 0, 0, 1, nal_type];
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn groups_sps_pps_idr_into_one_keyframe() {
        let mut stream = Vec::new();
        stream.extend(nal(7, b"sps"));
        stream.extend(nal(8, b"pps"));
        stream.extend(nal(5, b"idr"));
        stream.extend(nal(1, b"p1"));
        stream.extend(nal(1, b"p2"));

        let mut units = AnnexBUnits::new();
        let mut emitted = Vec::new();
        let mut emit = |unit| emitted.push(unit);
        // Split the input into awkward chunks to exercise the pending buffer.
        for chunk in stream.chunks(3) {
            units.push(chunk, &mut emit);
        }
        units.flush(&mut emit);

        assert_eq!(emitted.len(), 3);
        assert!(emitted[0].keyframe);
        assert_eq!(
            emitted[0].data,
            [nal(7, b"sps"), nal(8, b"pps"), nal(5, b"idr")].concat()
        );
        assert!(!emitted[1].keyframe);
        assert_eq!(emitted[1].data, nal(1, b"p1"));
        assert_eq!(emitted[2].data, nal(1, b"p2"));
    }

    #[test]
    fn aud_delimits_access_units() {
        let mut stream = Vec::new();
        stream.extend(nal(9, &[0x10]));
        stream.extend(nal(7, b"sps"));
        stream.extend(nal(8, b"pps"));
        stream.extend(nal(5, b"idr"));
        stream.extend(nal(9, &[0x30]));
        stream.extend(nal(1, b"p"));

        let mut units = AnnexBUnits::new();
        let mut emitted = Vec::new();
        let mut emit = |unit| emitted.push(unit);
        units.push(&stream, &mut emit);
        units.flush(&mut emit);

        assert_eq!(emitted.len(), 2);
        assert!(emitted[0].keyframe);
        assert!(emitted[0].data.starts_with(&[0, 0, 0, 1, 9]));
        assert!(!emitted[1].keyframe);
    }
}
