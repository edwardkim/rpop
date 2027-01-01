use super::original_source_root;
use pop_core::anim::seqtable::*;
use std::{collections::HashMap, fs};

fn opcode_table(source: &str) -> HashMap<&str, u8> {
    source
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split(';').next()?.split_once('=')?;
            let code = value.trim().parse::<i8>().ok()?;
            (code < 0).then_some((name.trim(), code as u8))
        })
        .collect()
}

// Merlin's :loop labels are local to the preceding global label.
fn symbol<'a>(scope: &'a str, name: &'a str) -> (&'a str, &'a str) {
    (if name.starts_with(':') { scope } else { "" }, name)
}

#[test]
#[ignore = "requires local Apple II files (make test-assets)"]
fn matches_all_animation_entrypoints_and_bytecode() {
    let source = original_source_root().join("Source");
    let table = fs::read_to_string(source.join("SEQTABLE.S")).expect("SEQTABLE.S");
    let data = fs::read_to_string(source.join("SEQDATA.S")).expect("SEQDATA.S");
    let opcodes = opcode_table(&table);
    assert_eq!(opcodes, opcode_table(&data));
    let engine_opcodes = HashMap::from([
        ("goto", OP_GOTO),
        ("aboutface", OP_ABOUTFACE),
        ("up", OP_UP),
        ("down", OP_DOWN),
        ("chx", OP_CHX),
        ("chy", OP_CHY),
        ("act", OP_ACT),
        ("setfall", OP_SETFALL),
        ("ifwtless", OP_IFWTLESS),
        ("die", OP_DIE),
        ("jaru", OP_JARU),
        ("jard", OP_JARD),
        ("effect", OP_EFFECT),
        ("tap", OP_TAP),
        ("nextlevel", OP_NEXTLEVEL),
    ]);
    assert_eq!(engine_opcodes, opcodes);

    let mut labels = HashMap::new();
    let mut words = Vec::new();
    let mut scope = "";
    let mut offset = 0;
    let mut entries = 0;
    let mut active = true;

    // Check bytes as we read them. Defer only the words that can point forward.
    for (index, line) in table.lines().enumerate() {
        let line_num = index + 1;
        let line = line.split(';').next().unwrap().trim_end();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        let (label, statement) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let mut fields = statement.split_whitespace();
        let op = fields.next().unwrap_or("");
        let arg = fields.next().unwrap_or("");
        match op {
            "do" => {
                assert_eq!(arg, "0", "SEQTABLE.S:{line_num}");
                active = false;
                continue;
            }
            "fin" => {
                active = true;
                continue;
            }
            _ if !active => continue,
            "=" | "tr" | "lst" | "lstdo" | "org" | "usr" => continue,
            _ => {}
        }
        assert!(fields.next().is_none(), "SEQTABLE.S:{line_num}");
        if !label.is_empty() {
            if !label.starts_with(':') {
                scope = label;
            }
            assert!(
                labels.insert(symbol(scope, label), offset).is_none(),
                "duplicate {label}"
            );
        }
        match op {
            "" => {}
            "db" => {
                for token in arg.split(',') {
                    let byte = opcodes
                        .get(token)
                        .copied()
                        .unwrap_or_else(|| token.parse::<i16>().unwrap() as u8);
                    assert_eq!(
                        SEQ_BYTES[offset], byte,
                        "SEQTABLE.S:{line_num} byte {offset}"
                    );
                    offset += 1;
                }
            }
            "dw" => {
                let entry = label.strip_prefix(':').map(|id| id.parse::<u8>().unwrap());
                if let Some(id) = entry {
                    entries += 1;
                    assert_eq!(id, entries);
                    assert_eq!(offset, usize::from(id - 1) * 2);
                }
                words.push((offset, symbol(scope, arg), entry, line_num));
                offset += 2;
            }
            "ds" => {
                assert_eq!(arg, "1");
                assert_eq!(SEQ_BYTES[offset], 0);
                offset += 1;
            }
            _ => panic!("unsupported directive at SEQTABLE.S:{line_num}: {op}"),
        }
    }
    assert_eq!(entries, 114);
    assert_eq!(offset, SEQ_BYTES.len());
    for (pos, target, entry, line_num) in words {
        // The port stores offsets from the start of the table, omitting its origin.
        let expected = u16::try_from(labels[&target]).unwrap();
        let actual = u16::from_le_bytes([SEQ_BYTES[pos], SEQ_BYTES[pos + 1]]);
        assert_eq!(actual, expected, "SEQTABLE.S:{line_num} target {target:?}");
        if let Some(id) = entry {
            assert_eq!(seq_entrypoint(id), Some(expected), "sequence {id}");
        }
    }
}
