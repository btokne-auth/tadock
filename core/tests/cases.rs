//! Changes every row of cases.md and compares the answer.

use tadock_core::case::Case::{Lower, Sentence, Title, Upper};

#[test]
fn every_case() {
    let (mut rows, mut wrong) = (0, Vec::new());
    let list = include_str!("cases.md").lines();
    for line in list.filter(|l| l.starts_with('|') && !l.starts_with("|---") && !l.starts_with("| Text |")) {
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        let [text, sentence, title] = cells[..] else { panic!("this row needs 3 cells: {line}") };
        rows += 1;
        for (case, wanted) in [(Sentence, sentence), (Title, title)] {
            let got = case.of(text);
            if got != wanted {
                wrong.push(format!("{text}\n    wanted: {wanted}\n    got:    {got}"));
            }
            // Doing it again changes nothing, except for names that were lost the first time.
            assert_eq!(case.of(&got).to_lowercase(), got.to_lowercase());
        }
    }
    assert!(rows > 25, "only {rows} rows were read");
    assert!(wrong.is_empty(), "{} are different:\n\n{}\n", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_letter() {
    let text = "Señor Peña, 3pm\n\tsa https://Example.com/Path ";
    assert_eq!(Upper.of(text), "SEÑOR PEÑA, 3PM\n\tSA HTTPS://EXAMPLE.COM/PATH ");
    assert_eq!(Lower.of(text), "señor peña, 3pm\n\tsa https://example.com/path ");
}

#[test]
fn lines() {
    // A list: every line is its own.
    let list = "- buy milk\n- call ana\n\n1. sign the form\n2. send it";
    assert_eq!(Sentence.of(list), "- Buy milk\n- Call ana\n\n1. Sign the form\n2. Send it");
    assert_eq!(Title.of("the end\nthe start of it"), "The End\nThe Start of It");
    // Lines that were only cut off, like in an email.
    let email = "please submit your timesheets before the break\nso everyone gets paid on time. thanks,\npau";
    assert_eq!(
        Sentence.of(email),
        "Please submit your timesheets before the break\nso everyone gets paid on time. Thanks,\nPau"
    );
    // Nothing else changes: spaces, tabs and empty lines stay.
    for case in [Upper, Lower, Sentence, Title] {
        assert_eq!(case.of(""), "");
        assert_eq!(case.of("  \n\t \n"), "  \n\t \n");
        assert_eq!(case.of(" a  b\n\n c ").to_lowercase(), " a  b\n\n c ");
    }
}
