//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_compile_that_cant_start_is_said_before_anything_runs() {
    let root = std::env::temp_dir().join(format!("proptastic-example-gone-{}", std::process::id()));
    let project = rust_project(&root, &root.join("bank"));
    let args = ["example".to_string()];
    let Ok(crate::line::Asked::Command(line)) = crate::line::read(&args) else {
        panic!("example isn't read as a command");
    };
    let words = crate::project::words(&line).unwrap();
    let environment = Environment::with(&[]);
    let asked = Asked {
        line: &line,
        words: &words,
        project: &project,
        environment: &environment,
        color: false,
    };
    let manifest = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"bank::transfers keeps","class":"bank::transfers","method":"keeps","signature":"keeps","key":"bank::transfers keeps","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":{"path":"bank/tests/transfers.rs","line":5}}
]}"#;
    let files = root.join("target/proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), manifest).unwrap();
    let property = proptastic_files::manifest::read(&files)
        .unwrap()
        .unwrap()
        .properties
        .remove(0);
    let module = Module {
        dir: root.clone(),
        files,
        path: String::new(),
    };
    let failure = checked(&(module, property.into()), &asked).err().unwrap();
    assert_eq!(failure.code, Code::Other);
    assert!(
        failure.message.starts_with("couldn't run cargo test ")
            && failure
                .message
                .contains(" --no-run -p bank --test transfers: "),
        "{}",
        failure.message
    );
    std::fs::remove_dir_all(root).ok();
}
