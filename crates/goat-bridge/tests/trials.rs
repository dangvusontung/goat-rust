use goat_bridge::api::{trial_contract, trial_match};
#[test]
fn trials_without_career() {
    let mut commands = vec![];
    loop {
        let view = trial_match(42, false, false, false, 35, commands.clone());
        if view.done {
            assert!(view.title.contains("1 – 1") && view.title.contains("8 lượt"));
            break;
        }
        assert!(commands.len() < 120);
        commands.push(if view.choices.is_empty() { -1 } else { -2 });
    }
    assert_eq!(trial_contract(0).choices.len(), 2);
    assert!(trial_contract(1).done);
    assert!(trial_contract(2).cue.contains("2/5"));
    assert!(trial_contract(3).cue.contains("miễn phạt"));
    assert!(trial_contract(4).cue.contains("Hoàn thành"));
}
