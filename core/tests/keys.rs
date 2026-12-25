use tadock_core::Keys;

#[test]
fn every_shortcut_reads_back() {
    let mut names = std::collections::HashSet::new();
    for code in 0..=0xFFu16 {
        for held in 0..16 {
            let on = |bit: i32| held & bit != 0;
            let keys = Keys { ctrl: on(1), alt: on(2), shift: on(4), win: on(8), code };
            if keys.trouble() != Some("Try another key") {
                assert_eq!(Keys::read(&keys.to_string()), Some(keys), "{keys}");
                assert!(names.insert(keys.to_string()), "{keys} is there twice");
            }
        }
    }
    assert_eq!(Keys::read("Ctrl + Alt + Q").unwrap().code, b'Q' as u16);
    for wrong in ["", "Ctrl", "Ctrl + ", "Ctrl + Alt + Banana", "q", "off"] {
        assert_eq!(Keys::read(wrong), None, "{wrong}");
    }
}

#[test]
fn shortcuts_that_would_be_in_the_way() {
    let trouble = |text: &str| Keys::read(text).unwrap().trouble();
    for fine in
        ["Ctrl + Alt + Q", "Ctrl + Shift + S", "Alt + F9", "Win + J", "Ctrl + Alt + Num +", "Ctrl + F4"]
    {
        assert_eq!(trouble(fine), None, "{fine}");
    }
    // Copying would stop working everywhere, and so would typing an S.
    for bad in ["Ctrl + C", "Shift + S", "S", "F5", "Alt + F4", "Alt + Space"] {
        assert!(trouble(bad).is_some(), "{bad}");
    }
    // Only Ctrl and Alt, without a key.
    assert!(Keys { ctrl: true, alt: true, code: 0x11, ..Keys::default() }.trouble().is_some());
}
