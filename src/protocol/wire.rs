//! OPOv1 `0xAA` framing + LEB128 lengths + slice reassembly.
//! Clean-room port of the framing logic from OneMinus + Buds (MIT).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpoMessage {
    pub cmd: u16,
    pub seq: u8,
    pub payload: Vec<u8>,
}

pub const START_BYTE: u8 = 0xAA;
pub const DEFAULT_BUDGET: usize = 660;
pub const MAX_FRAME_BYTES: usize = 4096;

fn leb128_size(len: usize) -> usize {
    if len < (1 << 7) {
        1
    } else if len < (1 << 14) {
        2
    } else {
        3
    }
}

fn write_leb128(dst: &mut Vec<u8>, mut value: usize) {
    loop {
        let mut b = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            b |= 0x80;
        }
        dst.push(b);
        if value == 0 {
            break;
        }
    }
}

fn whole_frame_size(msg_len: usize) -> usize {
    1 + leb128_size(2 + msg_len) + 2 + msg_len
}

fn slice_frame_size(slice_len: usize) -> usize {
    1 + leb128_size(3 + slice_len) + 3 + slice_len
}

fn build_slice_frame(slice: u8, fsn: Option<u8>, data: &[u8], from: usize, to: usize) -> Vec<u8> {
    let len = 2 + usize::from(fsn.is_some()) + (to - from);
    let mut buf = Vec::with_capacity(1 + leb128_size(len) + len);
    buf.push(START_BYTE);
    write_leb128(&mut buf, len);
    buf.push(slice);
    buf.push(0x00);
    if let Some(n) = fsn {
        buf.push(n);
    }
    buf.extend_from_slice(&data[from..to]);
    buf
}

/// Build a single un-sliced `0xAA` frame.
pub fn build_packet(cmd: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    let pay_len = payload.len();
    let total_len = 7 + pay_len;
    let mut buf = Vec::with_capacity(1 + 3 + total_len);
    buf.push(START_BYTE);
    write_leb128(&mut buf, total_len);
    buf.push(0x00);
    buf.push(0x00);
    buf.push((cmd & 0xFF) as u8);
    buf.push((cmd >> 8) as u8);
    buf.push(seq);
    buf.push((pay_len & 0xFF) as u8);
    buf.push((pay_len >> 8) as u8);
    buf.extend_from_slice(payload);
    buf
}

/// Encode a message into one whole frame or multiple slices.
pub fn encode(message: &OpoMessage, budget: usize) -> Vec<Vec<u8>> {
    let pay_len = message.payload.len();
    let mut msg = Vec::with_capacity(5 + pay_len);
    msg.push((message.cmd & 0xFF) as u8);
    msg.push((message.cmd >> 8) as u8);
    msg.push(message.seq);
    msg.push((pay_len & 0xFF) as u8);
    msg.push((pay_len >> 8) as u8);
    msg.extend_from_slice(&message.payload);

    if whole_frame_size(msg.len()) <= budget {
        return vec![build_slice_frame(0, None, &msg, 0, msg.len())];
    }

    let mut per_slice = 1usize;
    for s in (1..=budget).rev() {
        if slice_frame_size(s) <= budget {
            per_slice = s;
            break;
        }
    }

    let count = (msg.len() + per_slice - 1) / per_slice;
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let from = i * per_slice;
        let to = (from + per_slice).min(msg.len());
        let slice_type = if i == 0 {
            1
        } else if i == count - 1 {
            3
        } else {
            2
        };
        frames.push(build_slice_frame(slice_type, Some(i as u8), &msg, from, to));
    }
    frames
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub message: OpoMessage,
    pub raw_frame: Vec<u8>,
}

#[derive(Default)]
pub struct OpoPacketFramer {
    pending: Vec<u8>,
    slice_accum: Option<Vec<u8>>,
}

impl OpoPacketFramer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<DecodedFrame> {
        self.pending.extend_from_slice(chunk);
        let mut output = Vec::new();

        while !self.pending.is_empty() {
            let Some(start) = self.pending.iter().position(|&b| b == START_BYTE) else {
                self.pending.clear();
                break;
            };
            if start > 0 {
                self.pending.drain(..start);
            }

            let Some((total_len, len_bytes)) = try_read_leb128(&self.pending) else {
                if self.pending.len() >= 4 {
                    self.pending.remove(0);
                    continue;
                }
                break;
            };

            let frame_len = 1 + len_bytes + total_len;
            if total_len < 4 || frame_len > MAX_FRAME_BYTES {
                self.pending.remove(0);
                continue;
            }
            if self.pending.len() < frame_len {
                break;
            }

            let raw_frame: Vec<u8> = self.pending.drain(..frame_len).collect();
            let body_offset = 1 + len_bytes;
            let slice_flag = raw_frame[body_offset];
            let slice_kind = slice_flag & 0x03;

            if slice_kind == 0 {
                if total_len < 7 {
                    continue;
                }
                if let Some(msg) = parse_body(&raw_frame[body_offset + 2..]) {
                    output.push(DecodedFrame {
                        message: msg,
                        raw_frame,
                    });
                }
            } else {
                if total_len < 3 {
                    continue;
                }
                let part = &raw_frame[body_offset + 3..];
                match slice_kind {
                    1 => {
                        self.slice_accum = Some(part.to_vec());
                    }
                    2 | 3 => {
                        if let Some(acc) = self.slice_accum.as_mut() {
                            acc.extend_from_slice(part);
                            if slice_kind == 3 {
                                let joined = self.slice_accum.take().unwrap_or_default();
                                if let Some(msg) = parse_body(&joined) {
                                    output.push(DecodedFrame {
                                        message: msg,
                                        raw_frame,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        output
    }
}

pub fn try_read_leb128(buf: &[u8]) -> Option<(usize, usize)> {
    let mut value = 0usize;
    let max = buf.len().min(4);
    for i in 1..max {
        let b = buf[i];
        value |= ((b & 0x7F) as usize) << (7 * (i - 1));
        if b & 0x80 == 0 {
            return Some((value, i));
        }
    }
    None
}

fn parse_body(body: &[u8]) -> Option<OpoMessage> {
    if body.len() < 5 {
        return None;
    }
    let cmd = body[0] as u16 | ((body[1] as u16) << 8);
    let seq = body[2];
    let declared_len = body[3] as usize | ((body[4] as usize) << 8);
    let available = body.len() - 5;
    let take = declared_len.min(available);
    Some(OpoMessage {
        cmd,
        seq,
        payload: body[5..5 + take].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_id_frame_roundtrip_parse() {
        let hex = [
            0xAA, 0x0B, 0x00, 0x00, 0x03, 0x81, 0x02, 0x04, 0x00, 0x00, 0x14, 0x44, 0x06,
        ];
        let mut framer = OpoPacketFramer::new();
        let out = framer.push(&hex);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].message.cmd, 0x8103);
    }
}
