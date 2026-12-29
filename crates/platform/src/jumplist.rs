//! An app's jump list as Windows keeps it on disk: the tasks it offers, the things pinned to it,
//! and what it opened recently. Read on a worker thread; the files are small and the formats are
//! in `smooth_core::jumplist`.
use smooth_core::jumplist::{self, Cfb};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Head {
    /// What the app itself offers ("New window" and the like).
    Tasks,
    /// A named category of the app's own.
    Custom(String),
    Frequent,
    Recent,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub title: String,
    pub target: String,
    pub args: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub head: Head,
    pub items: Vec<Item>,
}

/// A jump list file, bounded: a corrupt or enormous one is not read into memory whole.
fn read_capped(path: &std::path::Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    std::fs::read(path).ok()
}

fn recent_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(r"Microsoft\Windows\Recent"))
}

fn title_of(link: &jumplist::Link) -> String {
    if !link.name.is_empty() {
        return link.name.clone();
    }
    // A task without a name of its own is its verb: the arguments, when they read like one.
    let args = link.args.trim();
    if !args.is_empty() && args.len() <= 48 && !args.contains(['"', '\\']) {
        return args.to_string();
    }
    file_name(&link.target)
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).trim_matches('\0').to_string()
}

fn item(link: jumplist::Link) -> Option<Item> {
    if link.target.is_empty() && link.args.is_empty() {
        return None;
    }
    Some(Item { title: title_of(&link), args: link.args, target: link.target })
}

fn dedupe(items: &mut Vec<Item>) {
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert((i.target.to_lowercase(), i.args.clone())));
}

/// Everything the jump list of this app holds, in the order the taskbar shows it.
pub fn for_app(app_id: &str, program: &str) -> Vec<Group> {
    let Some(base) = recent_dir() else { return vec![] };
    let candidates = jumplist::candidates(app_id, program);
    let mut out: Vec<Group> = vec![];
    for cand in &candidates {
        let custom_path = base.join("CustomDestinations").join(format!("{cand}.customDestinations-ms"));
        if let Some(raw) = read_capped(&custom_path) {
            for g in jumplist::custom(&raw) {
                let head = match g.kind {
                    0 => Head::Custom(g.name),
                    1 if g.known == 2 => Head::Recent,
                    1 => Head::Frequent,
                    _ => Head::Tasks,
                };
                let mut items: Vec<Item> = g.items.into_iter().filter_map(item).collect();
                dedupe(&mut items);
                if !items.is_empty() {
                    out.push(Group { head, items });
                }
            }
            if !out.is_empty() {
                break;
            }
        }
    }
    // What the app opened lately, newest first as Windows keeps it.
    let mut recent: Vec<Item> = vec![];
    for cand in &candidates {
        let auto_path = base.join("AutomaticDestinations").join(format!("{cand}.automaticDestinations-ms"));
        let Some(raw) = read_capped(&auto_path) else { continue };
        let Some(cfb) = Cfb::parse(&raw) else { continue };
        let Some(dl) = cfb.get("DestList") else { continue };
        for dest in jumplist::dest_list(dl) {
            // The DestList path is the destination; its link only adds a name and arguments.
            let linked = cfb.get(&format!("{:X}", dest.stream)).and_then(jumplist::link);
            let it = match linked {
                Some(l) => Item {
                    title: if l.name.is_empty() { file_name(&dest.path) } else { l.name },
                    target: dest.path.clone(),
                    args: if l.target.is_empty() || l.target.eq_ignore_ascii_case(&dest.path) { l.args } else { String::new() },
                },
                _ => Item { title: file_name(&dest.path), target: dest.path.clone(), args: String::new() },
            };
            if !it.target.is_empty() {
                recent.push(it);
            }
            if recent.len() >= 12 {
                break;
            }
        }
        if !recent.is_empty() {
            break;
        }
    }
    dedupe(&mut recent);
    if !recent.is_empty() {
        out.push(Group { head: Head::Recent, items: recent });
    }
    // The same thing once, wherever it first stood: a task that is also recent stays a task.
    let mut seen = std::collections::HashSet::new();
    for g in &mut out {
        g.items.retain(|i| seen.insert((i.target.to_lowercase(), i.args.clone())));
    }
    out.retain(|g| !g.items.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads the jump lists Windows keeps on this machine"]
    fn the_lists_of_explorer() {
        let groups = for_app("Microsoft.Windows.Explorer", r"C:\Windows\explorer.exe");
        for g in &groups {
            println!("{:?}", g.head);
            for i in &g.items {
                println!("  {} -> {} {}", i.title, i.target, i.args);
            }
        }
        assert!(!groups.is_empty(), "explorer has a list on a machine in use");
        // And one with tasks of its own, where the machine has it.
        for (id, exe) in [("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("", r"C:\Windows\System32\notepad.exe")] {
            let groups = for_app(id, exe);
            println!("{exe}: {} groups", groups.len());
            for g in &groups {
                println!("{:?}", g.head);
                for i in &g.items {
                    println!("  {:?} -> {:?} {:?}", i.title, i.target, i.args);
                }
            }
        }
    }
}
