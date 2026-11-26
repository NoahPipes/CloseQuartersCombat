use std::process::Command;

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cqc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn mapgen_writes_png_and_json() {
    let d = tmpdir("mapgen");
    let png = d.join("m.png");
    let json = d.join("m.json");
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .args(["mapgen", "--seed", "5", "--png"])
        .arg(&png)
        .arg("--json")
        .arg(&json)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&png).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
    assert_eq!(v["grid_size"], 100);
    assert_eq!(v["rows"].as_array().unwrap().len(), 100);
    assert_eq!(v["spawns"][0].as_array().unwrap().len(), 10);
    assert!(String::from_utf8_lossy(&out.stdout).contains("valid yes"));
}

#[test]
fn mapgen_loads_hand_made_map() {
    let d = tmpdir("handmap");
    let p = d.join("m.txt");
    std::fs::write(
        &p,
        "########\n#B....R#\n#..##..#\n#B....R#\n#......#\n#B.##.R#\n#......#\n########\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .args(["mapgen", "--map-file"])
        .arg(&p)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("#..##..#"));
}
