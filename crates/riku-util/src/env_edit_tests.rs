use super::*;

#[test]
fn a_new_key_goes_on_its_own_line_after_a_file_without_a_final_newline() {
    let text = edited("A=1\r\nB=$A", &[KeyEdit::Set("C", "true")]);

    assert_eq!(text, "A=1\r\nB=$A\nC=true\n");
}

#[test]
fn every_line_of_an_edited_key_changes_and_crlf_endings_stay() {
    let text = edited(
        "K=old\r\n# K=comment\r\nGONE=1\r\nK = again\r\n",
        &[KeyEdit::Set("K", "new"), KeyEdit::Remove("GONE")],
    );

    assert_eq!(text, "K=new\r\n# K=comment\r\nK=new\r\n");
}
