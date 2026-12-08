//! Bounded line reading for the stdio transport.

use std::io::{self, BufRead};

/// What one read produced.
#[derive(Debug, PartialEq, Eq)]
pub enum LineRead {
    /// A complete line (invalid UTF-8 is replaced, never fatal).
    Line(String),
    /// The line was longer than the cap; it was skipped up to its newline.
    TooLong,
}

/// Read one `\n`-terminated line of at most `cap` bytes; `None` at end of input.
pub fn read_capped_line<R: BufRead>(r: &mut R, cap: usize) -> io::Result<Option<LineRead>> {
    let mut buf: Vec<u8> = Vec::new();
    let mut too_long = false;
    let mut any = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        any = true;
        let (take, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !too_long {
            if buf.len() + take > cap + 1 {
                too_long = true;
                buf.clear();
            } else {
                buf.extend_from_slice(&chunk[..take]);
            }
        }
        r.consume(take);
        if done {
            break;
        }
    }
    if !any {
        return Ok(None);
    }
    if too_long {
        return Ok(Some(LineRead::TooLong));
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Some(LineRead::Line(
        String::from_utf8_lossy(&buf).into_owned(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_lines_and_strips_endings() {
        let mut c = Cursor::new(b"a\r\nbb\nlast".to_vec());
        assert_eq!(
            read_capped_line(&mut c, 16).unwrap(),
            Some(LineRead::Line("a".into()))
        );
        assert_eq!(
            read_capped_line(&mut c, 16).unwrap(),
            Some(LineRead::Line("bb".into()))
        );
        assert_eq!(
            read_capped_line(&mut c, 16).unwrap(),
            Some(LineRead::Line("last".into()))
        );
        assert_eq!(read_capped_line(&mut c, 16).unwrap(), None);
    }

    #[test]
    fn an_oversized_line_is_skipped_and_the_next_one_still_reads() {
        let mut data = vec![b'x'; 100];
        data.extend_from_slice(b"\nok\n");
        let mut c = Cursor::new(data);
        assert_eq!(
            read_capped_line(&mut c, 10).unwrap(),
            Some(LineRead::TooLong)
        );
        assert_eq!(
            read_capped_line(&mut c, 10).unwrap(),
            Some(LineRead::Line("ok".into()))
        );
    }

    #[test]
    fn a_line_exactly_at_the_cap_is_accepted() {
        let mut c = Cursor::new(b"abcd\n".to_vec());
        assert_eq!(
            read_capped_line(&mut c, 4).unwrap(),
            Some(LineRead::Line("abcd".into()))
        );
    }

    #[test]
    fn invalid_utf8_does_not_end_the_stream() {
        let mut c = Cursor::new(b"\xff\xfe\nnext\n".to_vec());
        assert!(matches!(
            read_capped_line(&mut c, 16).unwrap(),
            Some(LineRead::Line(_))
        ));
        assert_eq!(
            read_capped_line(&mut c, 16).unwrap(),
            Some(LineRead::Line("next".into()))
        );
    }
}
