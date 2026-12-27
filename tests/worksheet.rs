use flowsim::Project;

#[test]
fn barium_worksheet_opens_and_round_trips() {
    let mut project: Project =
        serde_json::from_str(include_str!("../examples/Barium sulphate.ofsim")).unwrap();
    assert!(project.valid());
    assert!(project.notes.iter().any(|n| n.text.contains("1,971.00")));
    project.notes[0].text.push_str(" (copy)");
    let reopened: Project = serde_json::from_slice(&serde_json::to_vec(&project).unwrap()).unwrap();
    assert!(reopened.valid());
    assert!(reopened.notes == project.notes);
    assert_eq!(reopened.names, project.names);
    assert!(reopened
        .data
        .cp
        .iter()
        .zip(project.data.cp)
        .all(|(a, b)| (a - b).abs() < 1e-12));
}
