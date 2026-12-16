/// Fixed shortcut choices; never require system-configuration or accessibility
/// changes. The OS can still reserve any preset, and users can use the timer.
pub fn presets(macos: bool) -> &'static [&'static str] {
    if macos {
        &["Ctrl+Shift+J", "Ctrl+Shift+K", "Ctrl+Shift+L"]
    } else {
        &["Ctrl+Shift+Space", "Alt+Shift+Space", "Ctrl+Shift+F8"]
    }
}

pub fn register_first(macos: bool, mut register: impl FnMut(&str) -> bool) -> Option<&'static str> {
    presets(macos).iter().copied().find(|key| register(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_uses_letters_only_and_does_not_change_other_platforms() {
        assert_eq!(
            presets(true),
            &["Ctrl+Shift+J", "Ctrl+Shift+K", "Ctrl+Shift+L"]
        );
        assert_eq!(
            presets(false),
            &["Ctrl+Shift+Space", "Alt+Shift+Space", "Ctrl+Shift+F8"]
        );
    }

    #[test]
    fn registration_tries_next_on_rejected_default() {
        let mut tries = Vec::new();
        assert_eq!(
            register_first(true, |key| {
                tries.push(key.to_owned());
                key == "Ctrl+Shift+K"
            }),
            Some("Ctrl+Shift+K")
        );
        assert_eq!(tries, ["Ctrl+Shift+J", "Ctrl+Shift+K"]);
    }

    #[test]
    fn all_presets_unavailable_leaves_manual_capture() {
        let mut count = 0;
        assert_eq!(
            register_first(true, |_| {
                count += 1;
                false
            }),
            None
        );
        assert_eq!(count, presets(true).len());
    }
}
