//! PS/2 keyboard poll — make/break; Enter submits, never power/reset.

#[derive(Clone, Copy, Debug)]
pub enum KeyEvent {
    Char(u8),
    Enter,
    Backspace,
    Escape,
    Other,
}

static mut SHIFT: bool = false;

pub fn poll() -> Option<KeyEvent> {
    unsafe {
        if inb(0x64) & 1 == 0 {
            return None;
        }
        let sc = inb(0x60);
        match sc {
            0x2A | 0x36 => {
                SHIFT = true;
                None
            }
            0xAA | 0xB6 => {
                SHIFT = false;
                None
            }
            0x1C => Some(KeyEvent::Enter),
            0x0E => Some(KeyEvent::Backspace),
            0x01 => Some(KeyEvent::Escape),
            s if s & 0x80 != 0 => None,
            s => scancode_to_ascii(s, SHIFT).map(KeyEvent::Char).or(Some(KeyEvent::Other)),
        }
    }
}

fn scancode_to_ascii(sc: u8, shift: bool) -> Option<u8> {
    // US Set-1 make codes
    let c = match sc {
        0x02 => b'1',
        0x03 => b'2',
        0x04 => b'3',
        0x05 => b'4',
        0x06 => b'5',
        0x07 => b'6',
        0x08 => b'7',
        0x09 => b'8',
        0x0A => b'9',
        0x0B => b'0',
        0x0C => b'-',
        0x0D => b'=',
        0x10 => b'q',
        0x11 => b'w',
        0x12 => b'e',
        0x13 => b'r',
        0x14 => b't',
        0x15 => b'y',
        0x16 => b'u',
        0x17 => b'i',
        0x18 => b'o',
        0x19 => b'p',
        0x1A => b'[',
        0x1B => b']',
        0x1E => b'a',
        0x1F => b's',
        0x20 => b'd',
        0x21 => b'f',
        0x22 => b'g',
        0x23 => b'h',
        0x24 => b'j',
        0x25 => b'k',
        0x26 => b'l',
        0x27 => b';',
        0x28 => b'\'',
        0x2B => b'\\',
        0x2C => b'z',
        0x2D => b'x',
        0x2E => b'c',
        0x2F => b'v',
        0x30 => b'b',
        0x31 => b'n',
        0x32 => b'm',
        0x33 => b',',
        0x34 => b'.',
        0x35 => b'/',
        0x39 => b' ',
        _ => return None,
    };
    if !shift {
        return Some(c);
    }
    Some(match c {
        b'1' => b'!',
        b'2' => b'@',
        b'3' => b'#',
        b'4' => b'$',
        b'5' => b'%',
        b'6' => b'^',
        b'7' => b'&',
        b'8' => b'*',
        b'9' => b'(',
        b'0' => b')',
        b'-' => b'_',
        b'=' => b'+',
        b'[' => b'{',
        b']' => b'}',
        b';' => b':',
        b'\'' => b'"',
        b'\\' => b'|',
        b',' => b'<',
        b'.' => b'>',
        b'/' => b'?',
        x if x.is_ascii_lowercase() => x.to_ascii_uppercase(),
        x => x,
    })
}

unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", in("dx") port, out("al") v, options(nostack, preserves_flags));
    v
}
