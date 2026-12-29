//! The virtual desktops Windows shows, by the identity it gives each one.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desktop {
    /// The GUID Windows knows the desktop by, as text.
    pub id: String,
    /// Its name, where the user gave it one; empty for the ones Windows only numbers.
    pub name: String,
}

impl Desktop {
    /// The same desktop, however the GUIDs are written.
    pub fn same(&self, other: &str) -> bool {
        norm(&self.id) == norm(other)
    }
    /// What to call it in a list: its name, or its number among the desktops.
    pub fn label(&self, number: usize) -> String {
        if self.name.is_empty() {
            format!("{number}")
        } else {
            self.name.clone()
        }
    }
}

/// A GUID as bare hex, so case and braces do not matter.
pub fn norm(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_compare_by_their_hex() {
        let d = Desktop { id: "{A1B2C3D4-1111-2222-3333-444455556666}".into(), name: String::new() };
        assert!(d.same("a1b2c3d4-1111-2222-3333-444455556666"));
        assert!(!d.same("{A1B2C3D4-1111-2222-3333-444455556667}"));
        assert_eq!(d.label(3), "3");
        assert_eq!(Desktop { name: "Work".into(), ..d }.label(3), "Work");
    }
}
