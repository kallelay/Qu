//! What a spawned function prints comes out when it is joined.

use qu_interp::Interp;

#[test]
fn join_shows_what_the_worker_printed() {
    let mut it = Interp::new();
    it.run("function f()\n print(\"in worker\")\n return 1\nend function\nw = spawn(\"f\")\nprint(\"main\")\nprint(join(w))").unwrap();
    assert_eq!(it.out, "main\nin worker\n1\n");
}

#[test]
fn a_failing_worker_shows_its_output_before_the_error() {
    let mut it = Interp::new();
    let err = it.run("function f()\n print(\"got this far\")\n error(\"boom\")\nend function\njoin(spawn(\"f\"))").unwrap_err();
    assert!(err.msg.contains("boom"), "{}", err.msg);
    assert_eq!(it.out, "got this far\n");
}
