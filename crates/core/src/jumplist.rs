//! What the taskbar jump lists hold: recent and frequent files, pinned things, and the tasks an
//! application offers. Everything is read from the files Windows leaves in
//! `Microsoft\Windows\Recent\{Automatic,Custom}Destinations`, named by a CRC-64 of the app id.
//!
//! The layouts follow the public format descriptions (Microsoft's [MS-SHLLINK] for the links and
//! the compound-file spec for the container); nothing here trusts a length without checking it
//! against what is actually there.
use std::collections::HashMap;

// ---------- the file name of an app's lists ----------

// The reflected CRC-64 Windows uses for app ids, polynomial 0x92C64265D32139A4.
const POLY: u64 = 0x92C6_4265_D321_39A4;

fn crc64(text: &str) -> String {
    let mut table = [0u64; 256];
    for (i, row) in table.iter_mut().enumerate() {
        let mut lv = i as u64;
        for _ in 0..8 {
            let odd = lv & 1 == 1;
            lv >>= 1;
            if odd {
                lv ^= POLY;
            }
        }
        *row = lv;
    }
    let mut crc = u64::MAX;
    for ch in text.chars() {
        let ch = ch.to_ascii_uppercase();
        let mut buf = [0u16; 2];
        for b in ch.encode_utf16(&mut buf).iter().flat_map(|u| u.to_le_bytes()) {
            crc = (crc >> 8) ^ table[((crc as u8) ^ b) as usize];
        }
    }
    format!("{crc:016x}")
}

/// Where an app's lists would be, for everything it is known by: its model id, and its program
/// path plain and with the known-folder heads Windows substitutes (the ones that matter for
/// programs: Windows itself, Program Files, AppData, the user folder).
pub fn candidates(app_id: &str, program: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |s: &str| {
        let h = crc64(s);
        if !out.contains(&h) {
            out.push(h);
        }
    };
    if !app_id.is_empty() {
        add(app_id);
    }
    if !program.is_empty() {
        let path = program.replace('/', "\\");
        add(&path);
        for v in known_heads(&path) {
            add(&v);
        }
    }
    out
}

const GUID_WINDOWS: &str = "{F38BF404-1D43-42F2-9305-67DE0B28FC23}";
const GUID_SYSTEM: &str = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}";
const GUID_SYSTEM_X86: &str = "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}";
const GUID_PROGRAM_FILES: &str = "{905E63B6-C1BF-494E-B29C-65B732D3D21A}";
const GUID_PROGRAM_FILES_X64: &str = "{6D809377-6AF0-444B-8957-A3773F02200E}";
const GUID_PROGRAM_FILES_X86: &str = "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}";
const GUID_PROGRAM_FILES_COMMON: &str = "{F7F1ED05-9F6D-47A2-AAAE-29D317C6F066}";
const GUID_PROGRAM_FILES_COMMON_X64: &str = "{6365D5A7-0F0D-45E5-87F6-0DA56B6A4F7D}";
const GUID_PROGRAM_FILES_COMMON_X86: &str = "{DE974D24-D9C6-4D3E-BF91-F4455120B917}";
const GUID_ROAMING: &str = "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}";
const GUID_LOCAL: &str = "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}";
const GUID_LOCAL_LOW: &str = "{A520A1A4-1780-4FF6-BD18-167343C5AF16}";
const GUID_PROFILE: &str = "{5E6C858F-0E22-4760-9AFE-EA3317B67173}";
const GUID_PUBLIC: &str = "{DFDF76A2-C82A-4D63-906A-5644AC457385}";
const GUID_PROGRAM_DATA: &str = "{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}";

fn strip_head<'a>(path: &'a str, head: &str) -> Option<&'a str> {
    let (p, h) = (path.as_bytes(), head.as_bytes());
    if p.len() >= h.len() && p[..h.len()].eq_ignore_ascii_case(h) {
        path.get(head.len()..)
    } else {
        None
    }
}

/// The same program path with a known-folder head, in each form the shell has been seen to use.
fn known_heads(path: &str) -> Vec<String> {
    // A drive letter, then the rest.
    let drive = path.get(..2);
    let Some(drive) = drive.filter(|d| d.as_bytes()[1] == b':') else { return vec![] };
    let rest = &path[2..];
    let mut out = vec![];
    let mut put = |s: String| out.push(s);
    if let Some(r) = strip_head(rest, "\\Windows\\") {
        put(format!("{GUID_WINDOWS}\\{r}"));
        for sys in ["System32\\", "SysWOW64\\", "SysNative\\"] {
            if let Some(f) = strip_head(r, sys) {
                put(format!("{GUID_SYSTEM}\\{f}"));
                put(format!("{GUID_SYSTEM_X86}\\{f}"));
            }
        }
    }
    if let Some(r) = strip_head(rest, "\\Program Files\\Common Files\\") {
        put(format!("{GUID_PROGRAM_FILES_COMMON}\\{r}"));
        put(format!("{GUID_PROGRAM_FILES_COMMON_X64}\\{r}"));
        put(format!("{GUID_PROGRAM_FILES_COMMON_X86}\\{r}"));
    } else if let Some(r) = strip_head(rest, "\\Program Files (x86)\\") {
        put(format!("{GUID_PROGRAM_FILES}\\{r}"));
        put(format!("{GUID_PROGRAM_FILES_X86}\\{r}"));
    } else if let Some(r) = strip_head(rest, "\\Program Files\\") {
        put(format!("{GUID_PROGRAM_FILES}\\{r}"));
        put(format!("{GUID_PROGRAM_FILES_X64}\\{r}"));
    }
    if let Some(r) = strip_head(rest, "\\ProgramData\\") {
        put(format!("{GUID_PROGRAM_DATA}\\{r}"));
    }
    if let Some(users) = strip_head(rest, "\\Users\\") {
        if let Some(r) = strip_head(users, "Public\\") {
            put(format!("{GUID_PUBLIC}\\{r}"));
            return out;
        }
        // users is <name>\...
        if let Some((_, after)) = users.split_once('\\') {
            put(format!("{GUID_PROFILE}\\{after}"));
            if let Some(r) = strip_head(after, "AppData\\Roaming\\") {
                put(format!("{GUID_ROAMING}\\{r}"));
            } else if let Some(r) = strip_head(after, "AppData\\LocalLow\\") {
                put(format!("{GUID_LOCAL_LOW}\\{r}"));
            } else if let Some(r) = strip_head(after, "AppData\\Local\\") {
                put(format!("{GUID_LOCAL}\\{r}"));
            }
        }
    }
    let _ = drive;
    out
}

// ---------- little readers ----------

fn u16(at: &[u8], o: usize) -> Option<u16> {
    at.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}
fn i16(at: &[u8], o: usize) -> Option<i16> {
    u16(at, o).map(|v| v as i16)
}
fn u32(at: &[u8], o: usize) -> Option<u32> {
    at.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn i32(at: &[u8], o: usize) -> Option<i32> {
    u32(at, o).map(|v| v as i32)
}
fn utf16(at: &[u8]) -> String {
    let units: Vec<u16> = at.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    String::from_utf16_lossy(&units)
}
fn ansi(at: &[u8]) -> String {
    // The shell link's ANSI strings are in the system's code page; lossy UTF-8 of the bytes is
    // wrong only past ASCII, where the UTF-16 form is in the file anyway. Most links are UTF-16.
    String::from_utf8_lossy(at).trim_end_matches('\0').to_string()
}

// ---------- the compound file (automatic destinations) ----------

const FREE: u32 = 0xFFFF_FFFF;
const NO_SECTOR: u32 = 0xFFFF_FFFF;
const STREAM_CAP: usize = 32 * 1024 * 1024;

/// The streams of an OLE compound file, by name.
pub struct Cfb {
    pub streams: HashMap<String, Vec<u8>>,
}

impl Cfb {
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.streams.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_slice())
    }

    pub fn parse(data: &[u8]) -> Option<Cfb> {
        if data.len() < 512 || data[..8] != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
            return None;
        }
        // Validate the shifts before shifting by them: a hostile header must not wrap or panic.
        let ss_shift = u16(data, 30)?;
        let mini_shift = u16(data, 32)?;
        if !(9..=12).contains(&ss_shift) || !(6..=12).contains(&mini_shift) || mini_shift > ss_shift {
            return None;
        }
        let ss = 1usize << ss_shift;
        let mini_ss = 1usize << mini_shift;
        let sector = |i: u32| -> Option<&[u8]> { data.get(512 + i as usize * ss..512 + (i as usize + 1) * ss) };
        // The FAT: file allocation table sectors, listed in the header and in DIFAT extensions.
        // A file holds at most this many sectors, so its lists are capped there and deduped: a
        // cyclic DIFAT must not inflate the table past the size of the file itself.
        let max_sectors = ((data.len() - 512) / ss + 1) as u32;
        fn add_at(seen: &mut std::collections::HashSet<u32>, fat_at: &mut Vec<u32>, s: u32, max_sectors: u32) {
            if s < max_sectors && s != FREE && seen.insert(s) {
                fat_at.push(s);
            }
        }
        let mut seen_at = std::collections::HashSet::new();
        let mut fat_at: Vec<u32> = vec![];
        for i in 0..109 {
            if let Some(s) = u32(data, 76 + i * 4) {
                add_at(&mut seen_at, &mut fat_at, s, max_sectors);
            }
        }
        let mut ext = u32(data, 68)?;
        for _ in 0..4096 {
            if ext >= 0xFFFFFFFA || ext >= max_sectors || !seen_at.insert(ext | 0x8000_0000) {
                break;
            }
            let Some(sec) = sector(ext) else { break };
            for i in 0..ss / 4 - 1 {
                if let Some(s) = u32(sec, i * 4) {
                    add_at(&mut seen_at, &mut fat_at, s, max_sectors);
                }
            }
            ext = u32(sec, ss - 4)?;
        }
        let mut fat: Vec<u32> = vec![];
        for s in &fat_at {
            let Some(sec) = sector(*s) else { continue };
            fat.extend((0..ss / 4).filter_map(|i| u32(sec, i * 4)));
        }
        let chain = |start: u32, cap: usize, table: &[u32], get: &dyn Fn(u32) -> Option<Vec<u8>>| -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();
            let mut at = start;
            // A table entry is used at most once on a sane chain; that bounds the loop however
            // big a sector of the table is.
            let mut guard = table.len().max(1);
            while at < 0xFFFFFFFA && guard > 0 {
                guard -= 1;
                let Some(bytes) = get(at) else { break };
                out.extend_from_slice(&bytes);
                if out.len() >= cap {
                    break;
                }
                at = if (at as usize) < table.len() { table[at as usize] } else { break };
            }
            out.truncate(cap.min(out.len()));
            out
        };
        let dir = chain(u32(data, 48)?, 4 * 1024 * 1024, &fat, &|i| sector(i).map(<[u8]>::to_vec));
        if dir.is_empty() {
            return None;
        }
        struct Entry {
            name: String,
            kind: u8,
            start: u32,
            size: u64,
        }
        let mut entries: Vec<Entry> = vec![];
        for chunk in dir.as_chunks::<128>().0 {
            let name_len = u16(chunk, 64).unwrap_or(0) as usize;
            if !(2..=64).contains(&name_len) {
                continue;
            }
            let Some(name_bytes) = chunk.get(..name_len - 2) else { continue };
            entries.push(Entry {
                name: utf16(name_bytes).trim_end_matches('\0').to_string(),
                kind: chunk[66],
                start: u32(chunk, 116).unwrap_or(NO_SECTOR),
                size: u64::from_le_bytes(chunk.get(120..128)?.try_into().ok()?),
            });
        }
        let root = entries.iter().find(|e| e.kind == 5)?;
        let mini_stream = chain(root.start, STREAM_CAP, &fat, &|i| sector(i).map(<[u8]>::to_vec));
        let first_mini_fat = u32(data, 60)?;
        let mini_fat_bytes = if first_mini_fat < 0xFFFFFFFA { chain(first_mini_fat, 4 * 1024 * 1024, &fat, &|i| sector(i).map(<[u8]>::to_vec)) } else { vec![] };
        let mini_fat: Vec<u32> = (0..mini_fat_bytes.len() / 4).filter_map(|i| u32(&mini_fat_bytes, i * 4)).collect();
        let cutoff = u32(data, 56).unwrap_or(4096) as u64;
        let mut streams = HashMap::new();
        for e in &entries {
            if e.kind != 2 || e.size > STREAM_CAP as u64 {
                continue;
            }
            let bytes = if e.size < cutoff {
                if mini_ss == 0 {
                    continue;
                }
                chain(e.start, e.size as usize, &mini_fat, &|i| {
                    let from = i as usize * mini_ss;
                    mini_stream.get(from..from + mini_ss).map(<[u8]>::to_vec)
                })
            } else {
                chain(e.start, e.size as usize, &fat, &|i| sector(i).map(<[u8]>::to_vec))
            };
            streams.insert(e.name.clone(), bytes);
        }
        Some(Cfb { streams })
    }
}

// ---------- the DestList (the order of things in an automatic list) ----------

#[derive(Clone, Debug, PartialEq)]
pub struct Dest {
    pub pinned: bool,
    pub path: String,
    /// The stream this destination's link is in, named by this in hex.
    pub stream: u32,
}

/// The entries of a DestList stream, most recent first, as the file keeps them.
pub fn dest_list(data: &[u8]) -> Vec<Dest> {
    if data.len() < 34 {
        return vec![];
    }
    let version = u32(data, 0).unwrap_or(1);
    let path_at = if version == 1 { 112 } else { 128 };
    let mut out = vec![];
    let mut at = 32usize;
    while at + path_at + 2 <= data.len() && out.len() < 4096 {
        let path_len = i16(data, at + path_at).unwrap_or(-1);
        if path_len < 1 || path_len as usize > 8192 {
            break;
        }
        let path_bytes = at + path_at + 2;
        let path_end = path_bytes + path_len as usize * 2;
        let Some(raw) = data.get(path_bytes..path_end) else { break };
        let entry = Dest { pinned: i32(data, at + 108) != Some(-1), path: utf16(raw), stream: u32(data, at + 88).unwrap_or(0) };
        let mut stride = path_end - at;
        if version != 1 {
            let Some(sps) = i32(data, path_end) else { break };
            if sps < 0 {
                break;
            }
            stride += 4 + sps as usize;
        }
        if !entry.path.trim_matches('\0').is_empty() {
            out.push(entry);
        }
        at += stride;
    }
    out
}

// ---------- a shell link ----------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub target: String,
    pub args: String,
    pub name: String,
    pub workdir: String,
}

const LNK_SIG: [u8; 20] = [0x4C, 0x00, 0x00, 0x00, 0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46];

/// The target, arguments and name of a shell link, when it has one.
pub fn link(data: &[u8]) -> Option<Link> {
    if data.len() < 76 || data[..20] != LNK_SIG[..20] {
        return None;
    }
    let flags = u32(data, 20)?;
    let unicode = flags & 0x80 != 0;
    let mut at = 76usize;
    // The link target identifier list.
    if flags & 0x0001 != 0 {
        let size = u16(data, at)? as usize;
        at += 2 + size;
    }
    let mut target = String::new();
    // LinkInfo: the base path of the target.
    if flags & 0x0002 != 0 {
        let info = data.get(at..)?;
        // VolumeIDOffset, LocalBasePathOffset, CommonNetworkRelativeOffset, CommonPathSuffixOffset.
        let local = u32(info, 16).unwrap_or(0) as usize;
        // The Unicode offsets only exist in the larger LinkInfo header; in the small one the
        // same bytes are the common path suffix offset, which is not a base path at all.
        let local_u = if u32(info, 4).unwrap_or(0) >= 36 { u32(info, 28).unwrap_or(0) as usize } else { 0 };
        if local_u > 0 {
            if let Some(raw) = info.get(local_u..) {
                target = utf16(raw).trim_end_matches('\0').to_string();
            }
        } else if local > 0 {
            if let Some(raw) = info.get(local..) {
                target = ansi(&raw[..raw.iter().position(|b| *b == 0).unwrap_or(raw.len())]);
            }
        }
        at += u32(info, 0).unwrap_or(0) as usize;
    }
    // StringData, in this order, for each flag that is set.
    let read = |data: &[u8], at: &mut usize| -> String {
        let Some(n) = u16(data, *at) else { return String::new() };
        *at += 2;
        let n = n as usize;
        if unicode {
            let Some(raw) = data.get(*at..*at + n * 2) else { return String::new() };
            *at += n * 2;
            utf16(raw)
        } else {
            let Some(raw) = data.get(*at..*at + n) else { return String::new() };
            *at += n;
            ansi(raw)
        }
    };
    let mut name = String::new();
    let mut relative = String::new();
    let mut workdir = String::new();
    let mut args = String::new();
    if flags & 0x0004 != 0 {
        name = read(data, &mut at);
    }
    if flags & 0x0008 != 0 {
        relative = read(data, &mut at);
    }
    if flags & 0x0010 != 0 {
        workdir = read(data, &mut at);
    }
    if flags & 0x0020 != 0 {
        args = read(data, &mut at);
    }
    if target.is_empty() {
        // A relative target goes with its working directory.
        target = if !relative.is_empty() && !workdir.is_empty() && !relative.contains(":\\") { format!("{}\\{}", workdir.trim_end_matches('\\'), relative.trim_start_matches('\\')) } else { relative };
    }
    Some(Link { target, args, name, workdir })
}

// ---------- custom destinations (pinned things and tasks) ----------

/// 0 custom (named), 1 known (1 frequent, 2 recent), 2 tasks.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub kind: i32,
    /// For a known category: 1 frequent, 2 recent.
    pub known: u32,
    pub name: String,
    pub items: Vec<Link>,
}

const FOOTER: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|i| &hay[*i..*i + needle.len()] == needle)
}

/// The categories of a custom destinations file, each with its links.
pub fn custom(data: &[u8]) -> Vec<Group> {
    if data.len() <= 24 || data[data.len() - 4..] != FOOTER {
        return vec![];
    }
    let mut footers: Vec<usize> = vec![];
    let mut at = 0;
    while let Some(p) = find(data, &FOOTER, at) {
        footers.push(p);
        at = p + 4;
    }
    let mut out: Vec<Group> = vec![];
    let mut start = 0usize;
    for &footer in &footers {
        let chunk = &data[start..footer];
        let head = if start == 0 { 12 } else { 0 };
        if chunk.len() > head + 4 {
            let kind = i32(chunk, head).unwrap_or(2);
            let mut fields = head + 4;
            let mut name = String::new();
            let known = if kind == 1 { u32(chunk, fields).unwrap_or(0) } else { 0 };
            if kind == 0 {
                let len = i16(chunk, fields).unwrap_or(0).max(0) as usize;
                fields += 2;
                if let Some(raw) = chunk.get(fields..fields + len * 2) {
                    name = utf16(raw).split('\0').next().unwrap_or("").to_string();
                }
            }
            // The links: each announced by the link signature, the ones after the first
            // preceded by a sixteen byte class id that is not part of the link.
            let mut starts: Vec<usize> = vec![];
            let mut scan = fields;
            while let Some(p) = find(chunk, &LNK_SIG, scan) {
                starts.push(p);
                scan = p + 1;
            }
            let mut items = vec![];
            for (i, &s) in starts.iter().enumerate() {
                let mut end = starts.get(i + 1).copied().unwrap_or(chunk.len());
                if i + 1 < starts.len() && end >= s + 16 && chunk[end - 16..end] == LNK_SIG[4..20] {
                    end -= 16;
                }
                if let Some(l) = chunk.get(s..end).and_then(link) {
                    if !l.target.is_empty() || !l.args.is_empty() {
                        items.push(l);
                    }
                }
            }
            out.push(Group { kind, known, name, items });
        }
        start = footer + 4;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_ids_of_known_programs() {
        // The AppID calculator's answers (Hexacorn), and Explorer's from the forensic corpora.
        assert_eq!(crc64("MICROSOFT.INTERNETEXPLORER.DEFAULT"), "28c8b86deab549a1");
        assert_eq!(crc64("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\notepad.exe"), "9b9cdc69c1c24e2b");
        assert_eq!(crc64("{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}\\notepad.exe"), "918e0ecb43d17e23");
        assert_eq!(crc64("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a");
    }

    #[test]
    fn candidates_include_the_known_folder_forms() {
        let c = candidates("Microsoft.Windows.Explorer", "");
        assert_eq!(c, ["f01b4d95cf55d32a"]);
        let c = candidates("", r"C:\Windows\System32\notepad.exe");
        assert!(c.contains(&"9b9cdc69c1c24e2b".to_string()), "{c:?}");
        assert!(c.contains(&"918e0ecb43d17e23".to_string()), "{c:?}");
    }

    fn small_link() -> Vec<u8> {
        // A link with a target in LinkInfo (ANSI) and a Unicode name and arguments.
        let mut v = vec![0u8; 76];
        v[..20].copy_from_slice(&LNK_SIG);
        v[20..24].copy_from_slice(&0xA6u32.to_le_bytes()); // info | name | args | unicode
        let target = b"C:\\Apps\\Thing.exe\0";
        let mut info = vec![0u8; 28];
        info[0..4].copy_from_slice(&((28 + target.len()) as u32).to_le_bytes());
        info[4..8].copy_from_slice(&28u32.to_le_bytes());
        info[8..12].copy_from_slice(&1u32.to_le_bytes());
        info[16..20].copy_from_slice(&28u32.to_le_bytes());
        v.extend_from_slice(&info);
        v.extend_from_slice(target);
        for s in ["Thing", "--open"] {
            v.extend_from_slice(&(s.chars().count() as u16).to_le_bytes());
            for u in s.encode_utf16() {
                v.extend_from_slice(&u.to_le_bytes());
            }
        }
        v
    }

    #[test]
    fn a_link_gives_its_target_arguments_and_name() {
        let l = link(&small_link()).unwrap();
        assert_eq!((l.target.as_str(), l.args.as_str(), l.name.as_str()), (r"C:\Apps\Thing.exe", "--open", "Thing"));
        assert!(link(&[0u8; 10]).is_none());
    }

    #[test]
    fn a_custom_file_gives_its_tasks() {
        let mut v = vec![0u8; 12];
        v[0..4].copy_from_slice(&2i32.to_le_bytes());
        v[4..8].copy_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&2i32.to_le_bytes()); // tasks
        v.extend_from_slice(&1i32.to_le_bytes()); // one entry
        v.extend_from_slice(&small_link());
        v.extend_from_slice(&FOOTER);
        let g = custom(&v);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].kind, 2);
        assert_eq!(g[0].items[0].target, r"C:\Apps\Thing.exe");
    }

    #[test]
    fn a_dest_list_gives_paths_in_order() {
        let mut v = vec![0u8; 32];
        v[0..4].copy_from_slice(&3u32.to_le_bytes());
        v[4..8].copy_from_slice(&2u32.to_le_bytes());
        for (id, pinned, path) in [(7u32, -1i32, r"C:\a.txt"), (3, 1, r"C:\b.txt")] {
            let mut e = vec![0u8; 130];
            e[88..92].copy_from_slice(&id.to_le_bytes());
            e[108..112].copy_from_slice(&pinned.to_le_bytes());
            e[128..130].copy_from_slice(&(path.chars().count() as u16).to_le_bytes());
            v.extend_from_slice(&e);
            for u in path.encode_utf16() {
                v.extend_from_slice(&u.to_le_bytes());
            }
            v.extend_from_slice(&0i32.to_le_bytes());
        }
        let d = dest_list(&v);
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].stream, d[0].pinned, d[0].path.as_str()), (7, false, r"C:\a.txt"));
        assert_eq!((d[1].stream, d[1].pinned, d[1].path.as_str()), (3, true, r"C:\b.txt"));
    }

    #[test]
    fn a_compound_file_gives_its_streams() {
        let cfb = Cfb::parse(include_bytes!("../tests/fixtures/tiny-destinations.ms")).unwrap();
        let dl = cfb.get("DestList").unwrap();
        let d = dest_list(dl);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].path, r"C:\a.txt");
        let l = cfb.get("1").and_then(link).unwrap();
        assert_eq!(l.target, r"C:\a.txt");
    }
}
