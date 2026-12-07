use super::*;

const CONFIG: &str = "CONSTANTS\n    Orders = {A, B}\nINIT Init\nNEXT Next\n";

/// A desk's spec, its Next a bulleted list inside another, as people write them.
const DESK: &str = r#"---- MODULE Desk ----
\* The desk, as designed: no history variable.
VARIABLES position, status
Init == position = 80 /\ status = [o \in Orders |-> "new"]
Reserve(o) == status[o] = "new" /\ status' = [status EXCEPT ![o] = "approved"]
              /\ UNCHANGED position
Execute(o) == status[o] = "approved" /\ position' = position + 15
              /\ status' = [status EXCEPT ![o] = "done"]
Audit == UNCHANGED <<position, status>>
Next == \/ \E o \in Orders : \/ Reserve(o)
                             \/ Execute(o)  (* a comment \/ Ignored(o) *)
        \/ Audit
====
"#;

#[test]
fn each_action_records_itself_and_its_arguments() {
    let written = of(DESK, CONFIG).unwrap();
    assert!(written.added);
    assert_eq!(written.name, "DeskFollowed");
    assert_eq!(
        written.module,
        "---- MODULE DeskFollowed ----\n\\* Written by proptastic: spec Desk, as checked for a \
         stateful test.\nEXTENDS Desk\n\nVARIABLE last\n\nFollowedInit == Init /\\ last = \
         <<\"Init\">>\n\nFollowedNext == ((\\E o \\in Orders : ((Reserve(o) /\\ last' = \
         <<\"Reserve\", o>>) \\/ (Execute(o) /\\ last' = <<\"Execute\", o>>))) \\/ (Audit /\\ \
         last' = <<\"Audit\">>))\n====\n"
    );
    assert_eq!(
        written.config,
        "CONSTANTS\n    Orders = {A, B}\nINIT FollowedInit\nNEXT FollowedNext\n"
    );
    assert_eq!(written.actions, ["Reserve", "Execute", "Audit"]);
}

#[test]
fn the_modules_for_the_specs_the_tests_follow_are_java_s() {
    let tla = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla");
    let read = |name: &str| std::fs::read_to_string(tla.join(name)).unwrap();
    let reserve = of(&read("Reserve.tla"), &read("Reserve.cfg")).unwrap();
    assert_eq!(
        reserve.module,
        "---- MODULE ReserveFollowed ----\n\\* Written by proptastic: spec Reserve, as checked \
         for a stateful test.\nEXTENDS Reserve\n\nVARIABLE last\n\nFollowedInit == Init /\\ \
         last = <<\"Init\">>\n\nFollowedNext == (\\E o \\in Orders : ((Reserve(o) /\\ last' = \
         <<\"Reserve\", o>>) \\/ (Execute(o) /\\ last' = <<\"Execute\", o>>) \\/ (Crash(o) /\\ \
         last' = <<\"Crash\", o>>) \\/ (Expire(o) /\\ last' = <<\"Expire\", o>>)))\n====\n"
    );
    assert!(reserve.config.ends_with(
        "INIT FollowedInit\nNEXT FollowedNext\nINVARIANT Within\nINVARIANT Accounted\n"
    ));
    let counter = of(&read("Counter.tla"), &read("Counter.cfg")).unwrap();
    assert!(counter.module.contains(
        "FollowedNext == ((Increment /\\ last' = <<\"Increment\">>) \\/ (Reset /\\ last' = \
         <<\"Reset\">>))\n"
    ));
    assert_eq!(
        counter.config,
        "CONSTANT Max = 8\nINIT FollowedInit\nNEXT FollowedNext\n"
    );
}

#[test]
fn the_graph_s_module_stops_tlc_past_ten_thousand_states() {
    let graph = graph(&of(DESK, CONFIG).unwrap());
    assert_eq!(graph.name, "DeskGraph");
    assert_eq!(
        graph.module,
        "---- MODULE DeskGraph ----\n\\* Written by proptastic: spec Desk's graph, dumped only up \
         to 10,000 states.\nEXTENDS DeskFollowed\n\nFollowedTLC == INSTANCE TLC\n\n\
         FollowedStates == FollowedTLC!TLCGet(\"distinct\") <= 10000\n====\n"
    );
    assert_eq!(
        graph.config,
        "CONSTANTS\n    Orders = {A, B}\nINIT FollowedInit\nNEXT FollowedNext\nINVARIANT \
         FollowedStates\n"
    );
    assert!(graph.added);
    assert_eq!(graph.actions, ["Reserve", "Execute", "Audit"]);
}

#[test]
fn a_spec_that_keeps_last_is_checked_as_it_is() {
    let spec = DESK.replace(
        "VARIABLES position, status",
        "VARIABLES position, last, status",
    );
    let written = of(&spec, CONFIG).unwrap();
    assert!(!written.added);
    assert_eq!(written.config, CONFIG);
    assert!(written.actions.is_empty());
    assert_eq!(
        written.module,
        "---- MODULE DeskFollowed ----\n\\* Written by proptastic: spec Desk, as checked for a \
         stateful test.\nEXTENDS Desk\n\n====\n"
    );
    let named = DESK.replace("VARIABLES position, status", "VARIABLE last");
    assert!(!of(&named, CONFIG).unwrap().added);
    // `last` elsewhere than in a declaration is a name proptastic adds.
    let elsewhere = DESK.replace(
        "VARIABLES position, status",
        "VARIABLES position, status\nlast == 1",
    );
    assert_eq!(
        of(&elsewhere, CONFIG).unwrap_err(),
        "the spec uses `last` at line 4, a name proptastic adds"
    );
    let after = DESK.replace(
        "VARIABLES position, status",
        "VARIABLES position status last",
    );
    assert!(of(&after, CONFIG).is_err());
}

#[test]
fn a_bullet_ends_at_its_column_not_at_the_end() {
    let spec = "---- MODULE Two ----\nVARIABLE x\nInit == x = 0\nNext ==\n  \\/ \\E n \\in {1, 2} \
                :\n       \\/ Up(n)\n       \\/ Down(n)\n  \\/ Reset\n====\n";
    let followed = of(spec, CONFIG).unwrap().module;
    assert!(
        followed.contains(
            "FollowedNext == ((\\E n \\in {1, 2} : ((Up(n) /\\ last' = <<\"Up\", n>>) \\/ \
             (Down(n) /\\ last' = <<\"Down\", n>>))) \\/ (Reset /\\ last' = <<\"Reset\">>))"
        ),
        "{followed}"
    );
}

#[test]
fn brackets_calls_and_a_lone_action_are_read() {
    let spec = |next: &str| format!("---- MODULE S ----\nVARIABLE x\nNext == {next}\n====\n");
    let followed = |next: &str| of(&spec(next), CONFIG).unwrap();
    assert!(followed("(A \\/ B(1, f[2])) \\/ C()").module.contains(
        "FollowedNext == (((A /\\ last' = <<\"A\">>) \\/ (B(1, f[2]) /\\ last' = <<\"B\", \
                 1, f[2]>>)) \\/ (C /\\ last' = <<\"C\">>))"
    ));
    let lone = followed("Step");
    assert!(
        lone.module
            .contains("FollowedNext == (Step /\\ last' = <<\"Step\">>)\n")
    );
    assert_eq!(lone.actions, ["Step"]);
    let twice = followed("A \\/ A");
    assert_eq!(twice.actions, ["A"]);
    let nested = followed("\\E a \\in {<<1, 2>>} : \\E b \\in (S) : Go(a, b)");
    assert!(nested.module.contains(
        "FollowedNext == (\\E a \\in {<<1, 2>>} : (\\E b \\in (S) : (Go(a, b) /\\ last' = \
         <<\"Go\", a, b>>)))"
    ));
}

#[test]
fn a_next_of_any_other_shape_is_refused_saying_where() {
    let spec = DESK.replace("\\/ Audit", "\\/ UNCHANGED position");
    assert_eq!(
        of(&spec, CONFIG).unwrap_err(),
        "Next has `UNCHANGED` at line 12, where it can have only actions joined by \\/, each \
         perhaps under \\E"
    );
    let conjunction = DESK.replace("\\/ Audit", "\\/ Audit /\\ position > 0");
    assert_eq!(
        of(&conjunction, CONFIG).unwrap_err(),
        "Next has `/\\` at line 12, where it can have only actions joined by \\/, each perhaps \
         under \\E"
    );
    let shape = |next: &str| {
        of(
            &format!("---- MODULE S ----\nNext == {next}\n====\n"),
            CONFIG,
        )
        .unwrap_err()
    };
    assert_eq!(shape(""), "Next ends where an action was expected");
    assert_eq!(shape("A \\/"), "Next ends where an action was expected");
    assert_eq!(shape("(A"), "Next ends early");
    assert_eq!(shape("\\E x"), "Next ends early");
    assert_eq!(
        shape("\\E : A"),
        "Next has `:` at line 2, where it can have only actions joined by \\/, each perhaps under \\E"
    );
    assert_eq!(shape("A(1"), "Next ends early");
    assert!(shape("(A))").starts_with("Next has `)`"));
    assert!(shape("A B").starts_with("Next has `B` at line 2"));
    let bullets = "---- MODULE S ----\nNext ==\n  \\/ A\n    B\n====\n";
    assert!(
        of(bullets, CONFIG)
            .unwrap_err()
            .starts_with("Next has `B` at line 4")
    );
}

#[test]
fn a_config_that_names_a_specification_or_no_next_is_refused() {
    let refused = of(DESK, "SPECIFICATION Spec\nINVARIANT Ok\n").unwrap_err();
    assert_eq!(
        refused,
        "the config names a SPECIFICATION: name its INIT and NEXT instead, which proptastic can \
         add a history variable to"
    );
    assert_eq!(
        of(DESK, "INIT Init\n").unwrap_err(),
        "the config names no NEXT"
    );
    assert_eq!(
        of(DESK, "NEXT Next\n").unwrap_err(),
        "the config names no INIT"
    );
    // The last of each is the one, and a comment names none.
    let twice = "INIT Other\nINIT Init\nNEXT Next \\* NEXT Gone\n";
    assert!(
        of(DESK, twice)
            .unwrap()
            .module
            .contains("FollowedInit == Init /\\")
    );
}

#[test]
fn a_name_proptastic_adds_is_refused() {
    let spec = DESK.replace("Audit ==", "FollowedNext == TRUE\nAudit ==");
    assert_eq!(
        of(&spec, CONFIG).unwrap_err(),
        "the spec uses `FollowedNext` at line 9, a name proptastic adds"
    );
    let traced = DESK.replace("Audit ==", "TracedSteps == TRUE\nAudit ==");
    assert!(of(&traced, CONFIG).is_err());
}

#[test]
fn a_spec_without_a_module_or_next_is_refused() {
    assert_eq!(
        of("VARIABLE x\n", CONFIG).unwrap_err(),
        "the spec has no MODULE line"
    );
    assert_eq!(
        of("MODULE\n", CONFIG).unwrap_err(),
        "the spec has no MODULE line"
    );
    let no_next = DESK.replace("Next ==", "Step ==");
    assert_eq!(
        of(&no_next, CONFIG).unwrap_err(),
        "the spec has no definition `Next ==` at the start of a line"
    );
    let indented = DESK.replace("Next ==", " Next ==");
    assert!(of(&indented, CONFIG).is_err());
    let later = DESK.replace("Next ==", "Next\n==");
    assert!(of(&later, CONFIG).is_err());
}

#[test]
fn the_config_s_init_and_next_are_renamed_once() {
    assert_eq!(
        rewritten("INIT  Init\nNEXT\tNext\nINIT Again"),
        "INIT  FollowedInit\nNEXT\tFollowedNext\nINIT Again"
    );
    assert_eq!(replaced("XINIT Init", "INIT", "F"), "XINIT Init");
    assert_eq!(replaced("INITs", "INIT", "F"), "INITs");
    assert_eq!(replaced("INIT ", "INIT", "F"), "INIT ");
    assert_eq!(replaced("_INIT A INIT B", "INIT", "F"), "_INIT A INIT F");
}

#[test]
fn source_is_tokens_its_comments_blanked() {
    assert_eq!(
        tokens::uncommented("a (* b\nc *) d \\* e\nf"),
        "a     \n     d     \nf"
    );
    assert_eq!(tokens::uncommented("(* open"), "(* open");
    let texts: Vec<String> = tokens::of("A == \\E x \\in {1} : <<\"s\\\"\">> /\\ x' >= 12\n  é")
        .unwrap()
        .into_iter()
        .map(|token| token.text)
        .collect();
    assert_eq!(
        texts,
        [
            "A",
            "==",
            "\\E",
            "x",
            "\\in",
            "{",
            "1",
            "}",
            ":",
            "<<",
            "\"s\\\"\"",
            ">>",
            "/\\",
            "x",
            "'",
            ">",
            "=",
            "12",
            "é"
        ]
    );
    let tokens = tokens::of("a\n  b c\n\"open").unwrap();
    let places: Vec<(usize, usize, bool)> = tokens
        .iter()
        .map(|token| (token.line, token.column, token.first))
        .collect();
    assert_eq!(
        places,
        [
            (1, 0, true),
            (2, 2, true),
            (2, 4, false),
            (3, 0, true),
            (3, 1, false)
        ]
    );
    assert_eq!((tokens[1].start, tokens[1].end), (4, 5));
    assert!(tokens[0].identifier() && !tokens[3].identifier());
    assert!(tokens::of("_x").unwrap().first().unwrap().identifier());
    assert_eq!(tokens::of("\\ x").unwrap()[0].text, "\\");
}

#[test]
fn a_token_of_no_characters_ends_the_read_naming_where() {
    let nothing = |_: &str| 0;
    assert_eq!(
        tokens::read("ab\n  cd", nothing),
        Err("the spec can't be read past byte 0, `a`: no token there takes a character".into())
    );
    let one_then_nothing = |rest: &str| usize::from(!rest.starts_with('c'));
    assert_eq!(
        tokens::read("ab\n  cd", one_then_nothing),
        Err("the spec can't be read past byte 5, `c`: no token there takes a character".into())
    );
    let spec = "---- MODULE S ----\nNext == A\n====\n";
    assert!(of(spec, CONFIG).is_ok());
}

#[test]
fn an_item_goes_on_over_lines_indented_past_its_bullet() {
    let spec = "---- MODULE S ----\nNext ==\n  \\/ A\n     \\/ B\n  \\/ C\n====\n";
    let followed = of(spec, CONFIG).unwrap();
    assert!(
        followed.module.contains(
            "FollowedNext == (((A /\\ last' = <<\"A\">>) \\/ (B /\\ last' = <<\"B\">>)) \\/ (C \
             /\\ last' = <<\"C\">>))"
        ),
        "{}",
        followed.module
    );
    let binders = "---- MODULE S ----\nNext == \\E x \\in {y \\in S : y > 1} : Go(x)\n====\n";
    assert!(
        of(binders, CONFIG)
            .unwrap()
            .module
            .contains("(\\E x \\in {y \\in S : y > 1} : (Go(x) /\\ last' = <<\"Go\", x>>))")
    );
    let shape = |next: &str| {
        of(
            &format!("---- MODULE S ----\nNext == {next}\n====\n"),
            CONFIG,
        )
        .unwrap_err()
    };
    assert_eq!(
        shape("\\E x \\in S :"),
        "Next ends where an action was expected"
    );
    assert!(shape("1").starts_with("Next has `1` at line 2"));
    let init = of(DESK, "INIT My_Init\nNEXT Next\n").unwrap();
    assert!(init.module.contains("FollowedInit == My_Init /\\"));
    assert_eq!(rewritten("INIT My_Init"), "INIT FollowedInit");
    assert!(tokens::of("a1").unwrap()[0].identifier());
    assert_eq!(tokens::of("_x").unwrap()[0].text, "_x");
    assert_eq!(tokens::uncommented("(* a * b *)x"), "           x");
}

#[test]
fn next_is_defined_at_the_start_of_a_line_and_a_bullet_is_first_on_its_own() {
    let spec = "---- MODULE S ----\nOther ==\n  Next == Wrong\nNext == Right\n====\n";
    assert!(of(spec, CONFIG).unwrap().module.contains("<<\"Right\">>"));
    let shape = |next: &str| {
        of(
            &format!("---- MODULE S ----\nNext == {next}\n====\n"),
            CONFIG,
        )
        .unwrap_err()
    };
    assert!(shape("(1)").starts_with("Next has `1` at line 2"));
    // A bullet at the list's column that isn't first on its line isn't another item.
    let inline = "---- MODULE S ----\nNext ==\n  \\/ A\n  \\/ B \\/ C\n====\n";
    assert!(of(inline, CONFIG).unwrap().module.contains(
        "((A /\\ last' = <<\"A\">>) \\/ ((B /\\ last' = <<\"B\">>) \\/ (C /\\ last' = <<\"C\">>)))"
    ));
}

#[test]
fn a_line_at_the_list_s_column_that_isn_t_a_bullet_ends_the_list() {
    let spec = "---- MODULE S ----\nNext ==\n  \\/ A\n  B\n====\n";
    assert!(
        of(spec, CONFIG)
            .unwrap_err()
            .starts_with("Next has `B` at line 4")
    );
}
