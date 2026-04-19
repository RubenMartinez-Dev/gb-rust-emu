/// Minimal serial port stub.
///
/// The Game Boy serial port is used by Blargg's test ROMs to output pass/fail
/// messages. We capture every byte written to SB (0xFF01) when a transfer is
/// triggered via SC (0xFF02) and store it in a buffer.
pub struct Serial {
    /// Serial data register (0xFF01).
    pub sb: u8,
    /// Serial control register (0xFF02).
    pub sc: u8,
    /// Captured output bytes (one per completed transfer).
    buffer: Vec<u8>,
}

impl Serial {
    pub fn new() -> Self {
        Self {
            sb: 0x00,
            sc: 0x00,
            buffer: Vec::new(),
        }
    }

    /// Called when SC is written. If bit 7 (transfer start) and bit 0
    /// (internal clock) are both set we immediately "complete" the transfer
    /// and capture the byte — a simplified model that works for test ROMs.
    pub fn write_sc(&mut self, val: u8, if_reg: &mut u8) {
        self.sc = val;
        if val & 0x81 == 0x81 {
            self.buffer.push(self.sb);
            self.sc &= !0x80; // clear transfer-start flag
            *if_reg |= crate::interrupts::SERIAL;
        }
    }

    /// Return the accumulated serial output as a UTF-8 string (lossy).
    pub fn output(&self) -> &[u8] {
        &self.buffer
    }

    pub fn output_str(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.buffer)
    }
}

impl Default for Serial {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_byte() {
        let mut serial = Serial::new();
        let mut if_reg = 0u8;
        serial.sb = b'A';
        serial.write_sc(0x81, &mut if_reg);
        assert_eq!(serial.output(), b"A");
        assert_ne!(if_reg & crate::interrupts::SERIAL, 0);
    }
}
