mod strpool;
use fxhash::{ FxBuildHasher, FxHashMap, FxHashSet };
use linked_hash_map::LinkedHashMap;
use std::borrow::Borrow;
use std::env;
use std::fs::File;
use std::hash::Hash;
use std::io::{ self, BufRead, BufReader, BufWriter, Error, ErrorKind, Read, Write };
use std::path::PathBuf;
use std::sync::LazyLock;
use strpool::StrPool;
pub type FxLinkedHashMap<K, V> = LinkedHashMap<K, V, FxBuildHasher>;
pub type SECCF<'a> = FxHashMap<&'a str, &'a str>;
pub type INICF<'a> = FxLinkedHashMap<&'a str, Section<'a>>;
pub struct Section<'a>(SECCF<'a>);
pub struct INI<'a>(INICF<'a>, SECCF<'a>, bool);
impl<'a> Section<'a> {
    fn new() -> Section<'a> {
    Section(FxHashMap::default())
}
}
pub static MATHEXP: LazyLock<FxHashSet<&'static str>> = LazyLock::new(|| {
let mut set = FxHashSet::with_capacity_and_hasher(8, FxBuildHasher::default());
set.insert("sin");
set.insert("cos");
set.insert("int");
set.insert("sqrt");
set
});
impl<'a> INI<'a> {
    pub fn init_global(&mut self) {
        let table: &mut SECCF = &mut self.1;
        for v in (&self.0).values() {
            for (k2, v2) in &v.0 {
                if k2.starts_with("@global ") {
                    table.insert(&k2[8..], v2);
                }
            }
        }
    }
    // get_define 原始值，节名，局部节，String::new()
    pub fn get_define<'b>(
    &self,
    var: &'b str,
    thisk: &str,
    thissec: &SECCF,
    buf: &'b mut String
    ) -> Option<&'b str> {
    let mut st: usize = 0;
    while st < var.len() {
        if let Some(start) = var[st..].find("${") {
            let start = start + st;
            if let Some(end) = find_str(var, '}', start + 2) {
                let end = end + (start + 2);
                let varm = var[start..end].trim();
                let mut x = 0;
                let mut y = 0;
                while x < varm.len() {
                    if let Some(i) = find_define_start(&varm[x..]) {
                        let i = x + i;
                        buf.push_str(&varm[y..i]);
                        let n = match find_define_end(varm, i + 1){
                            Some(sn) =>  sn + i + 1,
                            None => varm.len()
                        };
                        let rv = &varm[i..n];
                        if MATHEXP.get(rv).is_none() {
                            let vput = {
                                let mut skv = rv.splitn(2, |x| x == '.');
                                if let Some(vk) = skv.next() {
                                    if let Some(vv) = skv.next() {
                                        let seckv = match &vk {
                                            &"section" => thissec,
                                            val if val.eq(&thisk) => thissec,
                                            _ => {
                                                if let Some(getv) = (&self.0).get(vk) {
                                                    //self.0 put
                                                    &getv.0
                                                } else {
                                                    return None;
                                                }
                                            }
                                        };
                                        match seckv.get(vv) {
                                            Some(vr) => vr,
                                            None => {
                                                return None;
                                            }
                                        }
                                    } else {
                                        match
                                        thissec.get(
                                        format!("{}{}", "@define ", vk).as_str()
                                        )
                                        {
                                            Some(vr) => vr,
                                            None => {
                                                if let Some(v) = (&self.1).get(rv) {
                                                    //self.1 global
                                                    *v
                                                } else if let Some(v) = thissec.get(rv) {
                                                    v
                                                } else {
                                                    return None;
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    return None;
                                }
                            };
                            buf.push_str(vput);
                            y = n;
                        } else {
                            y = i;
                        }
                        x = n;
                    } else {
                        break;
                    }
                }
                buf.push_str(&varm[y..]);
                st = end;
            } else {
                break;
            }
        }
    }
    if st == 0 {
        return Some(var);
    }
    buf.push_str(&var[st..]);
    Some(buf.as_str())
}
}
pub fn find_str(src: &str, c: char, i: usize) -> Option<usize> {
    if i < src.len() {
        return src[i..].chars().position(|x| x == c);
    }
    None
}
pub fn find_define_start(var: &str) -> Option<usize> {
    var.chars().position(|x| x == '_' || (x >= 'a' && x <= 'z') || (x >= 'A' && x <= 'Z'))
}
pub fn find_define_end(src: &str, i: usize) -> Option<usize> {
    if i < src.len() {
        return src
        .chars()
        .position(|x: char| {
            x != '.' &&
            x != '_' &&
            (x < '0' || x > '9') &&
            (x < 'a' || x > 'z') &&
            (x < 'A' || x > 'Z')
        });
    }
    None
}
pub fn read_cnf_file<'a>(srcf: &PathBuf, strPool: &'a StrPool) -> Result<INICF<'a>, Error> {
let file = File::open(srcf)?;
read_cnf(&mut BufReader::new(file), strPool)
}
pub fn read_cnf<'a, R: Read>(
lte: &mut BufReader<R>,
strPool: &'a StrPool
) -> Result<INICF<'a>, Error> {
let mut table: INICF = FxLinkedHashMap::default();
let mut strbuf = String::new();
let mut linev = String::new();
let mut lastkey: Option<&str> = None;
let mut last: Option<&mut SECCF> = None;
'wh: loop {
linev.clear();
if lte.read_line(&mut linev)? == 0 {
    break;
}
let mut var = linev.trim();
if var.len() == 0 {
    continue;
}
let c: u8 = var.as_bytes()[0];
if c == b'#' {
    continue;
}
let skip = c == b'"';
let mut ispix = false;
strbuf.clear();
loop {
    let mut j: usize = 0;
    while j < var.len() {
        let (k, m) = match var[j..].find("\"\"\"") {
            Some(i) => {
                ispix = !ispix;
                (i + j, true)
            }
            None => (var.len(), false),
        };
        if !skip {
            strbuf.push_str(&var[j..k]);
        }
        if m {
            j = k + 3;
        } else {
            break;
        }
    }
    if ispix {
        linev.clear();
        if lte.read_line(&mut linev)? == 0 {
            return Err(io::Error::new(ErrorKind::UnexpectedEof, ""));
        }
        var = linev.trim();
    } else {
        if skip {
            continue 'wh;
        }
        var = &strbuf;
        break;
    }
}
let i: usize = var.len();
if i==0 {continue;}
i-= 1;
if var.as_bytes()[0] == b'[' && matches!(var[1..].find(']'),Some(x)if (x+1)==i) {
    if var[1..].starts_with("comment_") {
        last = None;
        lastkey = None;
    } else {
        let str = &var[1..i];
        if let Some(v) = table.get_mut(str) {
            last = Some(&mut v.0);
        } else {
            last = None;
        }
        lastkey = Some(strPool.push(str));
    }
} else if last.is_some() || lastkey.is_some() {
    let mut list = var.splitn(2, |c| c == ':' || c == '=');
    if let Some(key) = list.next() {
        if let Some(value) = list.next() {
            if last.is_none() {
                last = Some(
                &mut table
                .entry(strPool.push(unsafe { lastkey.unwrap_unchecked() }))
                .or_insert(Section::new()).0
                );
            }
            let mlast = unsafe { last.unwrap_unchecked() };
            mlast.insert(strPool.push(key.trim()), strPool.push(value.trim()));
            last = Some(mlast);
        }
    }
}
}
Ok(table)
}
pub fn main() {}