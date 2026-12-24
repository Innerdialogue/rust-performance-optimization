use perf_a_log_render::{render_log, Entry};

#[test]
fn empty_input_renders_empty_string() {
    assert_eq!(render_log(&[]), "");
}

#[test]
fn renders_one_line_per_entry_in_order() {
    let entries = [
        Entry {
            ts: 10,
            level: "INFO",
            message: "started",
        },
        Entry {
            ts: 11,
            level: "WARN",
            message: "slow query",
        },
        Entry {
            ts: 12,
            level: "ERROR",
            message: "timeout",
        },
    ];
    assert_eq!(
        render_log(&entries),
        "10,INFO,started\n11,WARN,slow query\n12,ERROR,timeout\n"
    );
}

#[test]
fn keeps_empty_fields_and_unicode_messages() {
    let entries = [
        Entry {
            ts: 0,
            level: "",
            message: "",
        },
        Entry {
            ts: 7,
            level: "INFO",
            message: "café naïve 東京",
        },
    ];
    assert_eq!(render_log(&entries), "0,,\n7,INFO,café naïve 東京\n");
}

#[test]
fn large_batch_has_expected_shape() {
    let entries: Vec<Entry<'static>> = (0..250)
        .map(|i| Entry {
            ts: i,
            level: "DEBUG",
            message: "tick",
        })
        .collect();
    let out = render_log(&entries);
    assert_eq!(out.lines().count(), 250);
    assert!(out.starts_with("0,DEBUG,tick\n"));
    assert!(out.ends_with("249,DEBUG,tick\n"));
}
