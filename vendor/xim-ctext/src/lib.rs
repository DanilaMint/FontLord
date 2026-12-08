//! Currently only support utf8 mode

#![no_std]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[cfg(feature = "std")]
use std::io::{self, Write};

const UTF8_START: &[u8] = &[0x1B, 0x25, 0x47];
const UTF8_END: &[u8] = &[0x1B, 0x25, 0x40];

/// Wrapper for reduce allocation
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct CText<'s> {
    utf8: &'s str,
}

impl<'s> fmt::Debug for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> fmt::Display for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> CText<'s> {
    pub const fn new(utf8: &'s str) -> Self {
        Self { utf8 }
    }

    pub const fn len(self) -> usize {
        self.utf8.len() + UTF8_START.len() + UTF8_END.len()
    }

    #[cfg(feature = "std")]
    pub fn write(self, mut out: impl Write) -> io::Result<usize> {
        let mut writed = 0;
        writed += out.write(UTF8_START)?;
        writed += out.write(self.utf8.as_bytes())?;
        writed += out.write(UTF8_END)?;
        Ok(writed)
    }
}

/// Encoding utf8 to COMPOUND_TEXT with utf8 escape
pub fn utf8_to_compound_text(text: &str) -> Vec<u8> {
    let mut ret = Vec::with_capacity(text.len() + 6);
    ret.extend_from_slice(UTF8_START);
    ret.extend_from_slice(text.as_bytes());
    ret.extend_from_slice(UTF8_END);
    ret
}

#[derive(Debug, Clone)]
pub enum DecodeError {
    InvalidEncoding,
    UnsupportedEncoding,
    Utf8Error(alloc::string::FromUtf8Error),
}

impl From<alloc::string::FromUtf8Error> for DecodeError {
    fn from(err: alloc::string::FromUtf8Error) -> Self {
        DecodeError::Utf8Error(err)
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEncoding => write!(f, "Invalid compound text"),
            Self::UnsupportedEncoding => write!(f, "This encoding is not supported yet"),
            Self::Utf8Error(e) => write!(f, "Not a valid utf8 {}", e),
        }
    }
}

macro_rules! decode {
    ($decoder:expr, $out:expr, $bytes:expr, $last:expr) => {
        loop {
            let (ret, _, _) = $decoder.decode_to_string($bytes, $out, $last);

            match ret {
                encoding_rs::CoderResult::InputEmpty => break,
                encoding_rs::CoderResult::OutputFull => {
                    $out.reserve(
                        $decoder
                            .max_utf8_buffer_length($bytes.len())
                            .unwrap_or_default(),
                    );
                }
            }
        }
    };
}

pub fn compound_text_to_utf8(bytes: &[u8]) -> Result<String, DecodeError> {
    let mut iter = bytes.iter();

    match iter.next() {
        None => Ok(String::new()),
        Some(0x1B) => {
            match (iter.next(), iter.next()) {
                // UTF-8
                (Some(0x25), Some(0x47)) => {
                    let left = iter.as_slice();
                    // Терминатор ESC % @ снимается только если он действительно
                    // присутствует: иначе текст обрезался бы на три байта.
                    let payload = match left.len().checked_sub(UTF8_END.len()) {
                        Some(cut) if &left[cut..] == UTF8_END => &left[..cut],
                        _ => left,
                    };
                    Ok(String::from_utf8(payload.to_vec())?)
                }
                // 94N
                (Some(0x24), Some(0x28)) => match iter.next() {
                    // JP
                    Some(0x42) => {
                        let left = iter.as_slice();
                        let mut decoder =
                            encoding_rs::ISO_2022_JP.new_decoder_without_bom_handling();
                        let mut out = String::new();

                        decode!(decoder, &mut out, &[0x1B, 0x24, 0x42], false);
                        decode!(decoder, &mut out, left, true);

                        Ok(out)
                    }

                    // CN
                    Some(0x41) => Err(DecodeError::UnsupportedEncoding),

                    // KR
                    Some(0x43) => Err(DecodeError::UnsupportedEncoding),

                    _ => Err(DecodeError::InvalidEncoding),
                },
                // Invalid encode
                _ => Err(DecodeError::InvalidEncoding),
            }
        }
        // unescaped string
        Some(_) => Ok(String::from_utf8(bytes.to_vec())?),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn korean() {
        const UTF8: &str = "가나다";
        const COMP: &[u8] = &[
            27, 37, 71, 234, 176, 128, 235, 130, 152, 235, 139, 164, 27, 37, 64,
        ];
        assert_eq!(crate::utf8_to_compound_text(UTF8), COMP);
        assert_eq!(crate::compound_text_to_utf8(COMP).unwrap(), UTF8);
    }

    #[test]
    fn iso_2011_jp() {
        const UTF8: &str = "東京";
        const COMP: &[u8] = &[27, 36, 40, 66, 69, 108, 53, 126];
        assert_eq!(crate::compound_text_to_utf8(COMP).unwrap(), UTF8);
    }

    /// UTF-8 с терминатором ESC % @ декодируется целиком.
    #[test]
    fn utf8_with_terminator() {
        const UTF8: &str = "Привет";
        let comp = crate::utf8_to_compound_text(UTF8);
        assert_eq!(crate::compound_text_to_utf8(&comp).unwrap(), UTF8);
    }

    /// Без терминатора ESC % @ текст не обрезается.
    #[test]
    fn utf8_without_terminator() {
        const UTF8: &str = "Привет";
        let mut comp = crate::utf8_to_compound_text(UTF8);
        comp.truncate(comp.len() - 3);
        assert_eq!(crate::compound_text_to_utf8(&comp).unwrap(), UTF8);
    }

    /// Кириллица в виде UTF-8 декодируется без потерь.
    #[test]
    fn utf8_cyrillic() {
        const UTF8: &str = "Жди меня";
        let comp = crate::utf8_to_compound_text(UTF8);
        assert_eq!(crate::compound_text_to_utf8(&comp).unwrap(), UTF8);
    }

    /// Строка без escape-последовательностей декодируется как есть.
    #[test]
    fn plain_string_without_escapes() {
        assert_eq!(crate::compound_text_to_utf8(b"hello").unwrap(), "hello");
        assert_eq!(crate::compound_text_to_utf8(b"").unwrap(), "");
    }

    /// Повреждённый UTF-8 даёт ошибку, а не панику.
    #[test]
    fn broken_utf8_returns_error() {
        // Обрезанный посередине многобайтовый символ.
        let broken = [0x1B, 0x25, 0x47, 0xD0];
        assert!(crate::compound_text_to_utf8(&broken).is_err());

        // Незавершённая escape-последовательность.
        assert!(crate::compound_text_to_utf8(&[0x1B, 0x25]).is_err());
    }
}
