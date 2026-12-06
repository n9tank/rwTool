use std::cell::UnsafeCell;

pub struct StrPool(UnsafeCell<Vec<String>>);

impl StrPool {
    pub fn new() -> StrPool {
        StrPool(UnsafeCell::new(Vec::new()))
    }

    pub fn push<'a>(&'a self, string: &str) -> &'a str {
        let bylen = string.len();
        unsafe {
            let chunks = &mut *self.0.get();
            for buf in chunks.iter_mut() {
                let i = buf.len();
                if buf.capacity() - i >= bylen {
                    buf.push_str(string);
                    let ptr = buf.as_ptr().add(i);
                    return std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, bylen));
                }
            }
            let cap = if bylen < 8192 { 8192 } else { bylen };
            let mut buf = String::with_capacity(cap);
            buf.push_str(string);
            let ptr = buf.as_ptr();
            chunks.push(buf);
            std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, bylen))
        }
    }
}
